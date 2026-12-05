//! The enumeration job: one repository per transaction (artifacts, `artifact.discovered`,
//! cursor), so a stopped, snoozed or late job resumes after its last recorded repository.

mod record;

use std::time::{Duration, Instant};

use armoury_httpapi::models::FailureCode;
use riverqueue::jiff::Timestamp;
use riverqueue::{
    Job, JobArgs, WorkCancelled, WorkContext, WorkError, WorkOutcome, Worker, WorkerTimeout,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{
    Credentials, Error, Failure, Inventory,
    discovery::{Cursor, Session},
};
use record::{After, Written};

/// The River queue of the inventory jobs.
pub const QUEUE: &str = "inventory";
/// A job snoozes after this long, so one large registry never meets the job timeout.
const BUDGET: Duration = Duration::from_secs(5 * 60);
const JOB_TIMEOUT: Duration = Duration::from_secs(15 * 60);
/// An attempt ends itself before River's timeout aborts it, so its failure is recorded.
const DEADLINE: Duration = Duration::from_secs(14 * 60);
/// A repository with images commits at once; those without commit at most this often, since a
/// large catalog is mostly empty names and each commit is a database round trip.
const COMMIT_EVERY: Duration = Duration::from_secs(1);
/// The wait before the next run after the budget, or after an edit changed the settings.
const PAUSE: Duration = Duration::from_secs(1);
const FIRST_RETRY: Duration = Duration::from_secs(60);
const LONGEST_RETRY: Duration = Duration::from_secs(60 * 60);
const ACTOR: &str = "system:inventory";

/// Enumerates one connection; unique per connection while not finalised, and never discarded:
/// River stores at most 32767 attempts, and the last one snoozes instead of failing.
#[derive(Clone, Debug, Deserialize, Serialize, JobArgs)]
#[river(
    kind = "inventory.enumerate",
    queue = "inventory",
    max_attempts = 32767,
    unique(by_args, by_state(available, pending, running, retryable, scheduled))
)]
pub struct Enumerate {
    pub connection_id: Uuid,
}

/// The wait after the `failures`-th failure: 1 min, doubled each time, at most 1 h.
pub fn backoff(failures: i32) -> Duration {
    let doublings = u32::try_from(failures.saturating_sub(1))
        .unwrap_or(0)
        .min(6);
    (FIRST_RETRY * 2_u32.pow(doublings)).min(LONGEST_RETRY)
}

#[derive(Clone, Debug)]
pub struct Enumerator {
    inventory: Inventory,
}

impl Enumerator {
    pub fn new(inventory: Inventory) -> Self {
        Self { inventory }
    }

    /// Enumerates from the stored cursor while the settings stay `expected`.
    async fn run(&self, id: Uuid, expected: &[u8], started: Instant) -> Result<WorkOutcome, Error> {
        let pool = self.inventory.store.pool();
        // A deleted connection has nothing left to enumerate.
        let Some((target, sealed)) = self.inventory.store.target(id).await? else {
            return Ok(WorkOutcome::Complete);
        };
        let credentials = match sealed {
            None => Credentials::default(),
            Some(sealed) => self
                .inventory
                .keys
                .open(id, &sealed)
                .ok()
                .and_then(|plain| serde_json::from_slice(&plain).ok())
                .ok_or_else(|| Error::Registry(unreadable()))?,
        };
        let mut session = Session::open(&target, &credentials, &self.inventory.endpoints)
            .await
            .map_err(|failure| shown(failure, &credentials, None))?;
        let mut cursor = record::cursor(pool, id).await?;
        loop {
            let page = session
                .next_page(&target, &cursor)
                .await
                .map_err(|failure| shown(failure, &credentials, Some(&session)))?;
            let mut missing = cursor.missing.clone();
            let count = page.repositories.len();
            // An empty page still records its step, so the cursor moves past it.
            let mut index = cursor.skip.min(count);
            let mut committed = Instant::now();
            loop {
                let repository = page.repositories.get(index);
                let images = match repository {
                    None => Vec::new(),
                    Some(name) => match session.images(name).await {
                        Ok(images) => images,
                        // A listed name is reported after the last page; any other just went away.
                        // NOTE: GHCR answers 401, not 404, for a name it does not have.
                        Err(failure)
                            if failure.code == FailureCode::NotFound
                                || (page.listed && failure.code == FailureCode::Unauthorized) =>
                        {
                            if page.listed {
                                missing.push(name.clone());
                            }
                            Vec::new()
                        }
                        Err(failure) => return Err(shown(failure, &credentials, Some(&session))),
                    },
                };
                index += 1;
                let last = index >= count;
                let due = !images.is_empty()
                    || last
                    || committed.elapsed() >= COMMIT_EVERY
                    || started.elapsed() >= BUDGET;
                if !due {
                    continue;
                }
                let after = match &page.next {
                    _ if !last => After::Resume(Cursor {
                        skip: index,
                        missing: missing.clone(),
                        ..cursor.clone()
                    }),
                    Some(next) => After::Resume(Cursor {
                        missing: missing.clone(),
                        ..next.clone()
                    }),
                    None if missing.is_empty() => After::Done,
                    None => After::Missing,
                };
                let name = repository.map_or("", String::as_str);
                match record::repository(pool, id, expected, name, &images, after).await? {
                    Written::Yes => {}
                    Written::Gone => return Ok(WorkOutcome::Complete),
                    Written::Changed => return Ok(WorkOutcome::Snooze(PAUSE)),
                }
                committed = Instant::now();
                if last {
                    break;
                }
                if started.elapsed() >= BUDGET {
                    return Ok(WorkOutcome::Snooze(PAUSE));
                }
            }
            match page.next {
                Some(next) => cursor = Cursor { missing, ..next },
                None if missing.is_empty() => return Ok(WorkOutcome::Complete),
                None => {
                    let failure = Failure::new(
                        FailureCode::NotFound,
                        format!(
                            "the registry has no repository {}, or refuses to read it",
                            missing.join(", ")
                        ),
                    );
                    return Err(shown(failure, &credentials, Some(&session)));
                }
            }
            if started.elapsed() >= BUDGET {
                return Ok(WorkOutcome::Snooze(PAUSE));
            }
        }
    }

    /// Records a failed attempt (best effort), then gives River the error, so the job retries
    /// after its backoff, or a snooze on the last attempt, so it is never discarded.
    async fn failed(
        &self,
        job: &Job<Enumerate>,
        expected: Option<&[u8]>,
        error: Error,
    ) -> Result<WorkOutcome, Error> {
        let id = job.args.connection_id;
        let failure = public(&error);
        let wait = backoff(job.row.attempt);
        tracing::warn!(connection_id = %id, code = %failure.code, %error, retry_in = ?wait, "enumeration failed");
        match record::failure(self.inventory.store.pool(), id, expected, &failure, wait).await {
            Ok(Written::Yes) => {}
            Ok(Written::Gone) => return Ok(WorkOutcome::Complete),
            Ok(Written::Changed) => return Ok(WorkOutcome::Snooze(PAUSE)),
            Err(write) => {
                tracing::warn!(connection_id = %id, error = %write, "recording the enumeration failure failed");
            }
        }
        // A snooze keeps the attempt count, so the job never runs out of attempts.
        if job.row.attempt >= job.row.max_attempts {
            return Ok(WorkOutcome::Snooze(wait));
        }
        Err(error)
    }
}

impl Worker<Enumerate> for Enumerator {
    type Error = Error;

    fn next_retry(&self, job: &Job<Enumerate>, _: &WorkError, _: Timestamp) -> Option<Duration> {
        Some(backoff(job.row.attempt))
    }

    fn timeout(&self, _: &Job<Enumerate>) -> WorkerTimeout {
        WorkerTimeout::After(JOB_TIMEOUT)
    }

    async fn work(&self, context: WorkContext, job: Job<Enumerate>) -> Result<WorkOutcome, Error> {
        let id = job.args.connection_id;
        let expected = match record::settings(self.inventory.store.pool(), id).await {
            Ok(Some(settings)) => settings,
            Ok(None) => return Ok(WorkOutcome::Complete),
            Err(error) => return self.failed(&job, None, error).await,
        };
        let attempt = tokio::time::timeout(DEADLINE, self.run(id, &expected, Instant::now()));
        // At shutdown the attempt stops at once; River makes the job available again.
        let result = tokio::select! {
            () = context.cancellation_token().cancelled() => return Err(WorkCancelled.into()),
            finished = attempt => finished.unwrap_or_else(|_| Err(Error::Registry(late()))),
        };
        match result {
            Err(error) => self.failed(&job, Some(&expected), error).await,
            outcome => outcome,
        }
    }
}

/// A registry failure without any secret of the connection or of its session.
fn shown(failure: Failure, credentials: &Credentials, session: Option<&Session>) -> Error {
    let mut secrets = credentials.secrets();
    secrets.extend(session.map(Session::secrets).unwrap_or_default());
    Error::Registry(failure.redacted(&secrets))
}

/// What the connection shows: the registry's failure, or a stable code and plain words for
/// Armoury's own (database, keys, queue).
fn public(error: &Error) -> Failure {
    match error {
        Error::Registry(failure) => failure.clone(),
        Error::Keyring(_) => unreadable(),
        _ => Failure::new(
            FailureCode::ProviderError,
            "Armoury could not read or record this enumeration in its database; it tries again",
        ),
    }
}

fn late() -> Failure {
    Failure::new(
        FailureCode::Unreachable,
        "the enumeration did not finish in time; the next attempt resumes after the last recorded repository",
    )
}

fn unreadable() -> Failure {
    Failure::new(
        FailureCode::CredentialsUnreadable,
        "the stored credentials do not open with the configured master key",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backoff_doubles_from_one_minute_to_one_hour() {
        let minutes: Vec<u64> = (1..=9).map(|n| backoff(n).as_secs() / 60).collect();
        assert_eq!(minutes, [1, 2, 4, 8, 16, 32, 60, 60, 60]);
        assert_eq!(
            backoff(0),
            FIRST_RETRY,
            "a first attempt waits the first delay"
        );
        assert_eq!(backoff(i32::MAX), LONGEST_RETRY);
    }

    #[test]
    fn the_insert_options_pin_queue_uniqueness_and_attempts() {
        let options = Enumerate::default_insert_opts();
        assert_eq!(options.max_attempts(), Some(i32::from(i16::MAX)));
        assert_eq!(options.queue(), Some(QUEUE));
        let unique = options.unique().unwrap();
        assert!(unique.by_args());
        assert!(
            !unique
                .by_state()
                .unwrap()
                .contains(&riverqueue::JobState::Completed)
        );
    }
}
