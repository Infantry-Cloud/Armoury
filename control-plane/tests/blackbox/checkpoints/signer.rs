//! A migrated store and a control plane that signs with its own key: its checkpoint runs, its
//! restarts with another key, and the reports that the tests read from it.

use serde_json::{Value, json};
use sqlx::PgPool;

use super::{
    SEALS_WITHIN, Sealed, checkpoint_warning,
    key::{Env, SigningKey},
    verification, wait_sealed,
};
use crate::blackbox::{
    Finished, Server, TestResult, becomes_true,
    bundle::Workspace,
    database::Store,
    evidence::{Entry, append},
};

/// A migrated store and a control plane that signs with its own key.
pub struct Signer {
    /// Before `store`: fields drop in this order, and a live server holds the database.
    pub server: Server,
    pub store: Store,
    pub work: Workspace,
    pub key: SigningKey,
    /// The signing settings of `server`; the `armoury ledger` runs get them too.
    pub env: Env,
    /// The settings of the starts so far on top of the key's; each restart applies them again.
    settings: Env,
    /// A session of the lowest role.
    pub auditor: String,
}

impl Signer {
    /// A control plane with a key as the chart generates it and the real cosign, then `settings`
    /// (which win); without `ARMOURY_LEDGER_CHECKPOINT_INTERVAL` the interval is the default.
    pub async fn start(
        superuser: &PgPool,
        label: &str,
        settings: &[(&'static str, String)],
    ) -> TestResult<Self> {
        let work = Workspace::create(label)?;
        let key = SigningKey::generated(&work, "signing")?;
        Self::start_with(superuser, label, work, key, settings).await
    }

    pub async fn start_with(
        superuser: &PgPool,
        label: &str,
        work: Workspace,
        key: SigningKey,
        settings: &[(&'static str, String)],
    ) -> TestResult<Self> {
        let mut store = Store::create(superuser, label).await?;
        let settings = owned(settings);
        let mut env = key.env(&[])?;
        env.extend(settings.clone());
        store.settings.serve_env.extend(env.clone());
        let server = store.settings.serve()?;
        let auditor = store.session_for("auditor").await?;
        Ok(Self {
            store,
            work,
            key,
            env,
            settings,
            server,
            auditor,
        })
    }

    /// Stops the control plane and starts it again with the same key; it trusts the public keys of
    /// `previous` and no other earlier key.
    pub fn restarted(self, previous: &[&SigningKey]) -> TestResult<Self> {
        self.restarted_with(previous, &[])
    }

    /// As `restarted`, with `changes` on top of the settings of the earlier starts, which stay.
    pub fn restarted_with(
        self,
        previous: &[&SigningKey],
        changes: &[(&'static str, String)],
    ) -> TestResult<Self> {
        let Self {
            mut store,
            work,
            key,
            server,
            auditor,
            mut settings,
            ..
        } = self;
        drop(server);
        settings.extend(owned(changes));
        let mut env = key.env(previous)?;
        env.extend(settings.clone());
        store.settings.serve_env.extend(env.clone());
        let server = store.settings.serve()?;
        Ok(Self {
            store,
            work,
            key,
            env,
            settings,
            server,
            auditor,
        })
    }

    /// A key rotation: stops the control plane and starts it again with `next`; the old public key
    /// is in `previousPublicKeys` when `trusted`. Gives the old key too.
    pub fn rotated(mut self, next: SigningKey, trusted: bool) -> TestResult<(Self, SigningKey)> {
        let old = std::mem::replace(&mut self.key, next);
        let previous: &[&SigningKey] = if trusted { &[&old] } else { &[] };
        Ok((self.restarted(previous)?, old))
    }

    /// `armoury ledger checkpoint`: one run of the checkpoint job now.
    pub fn checkpoint(&self) -> TestResult<Finished> {
        self.store.settings.ledger(&self.env, &["checkpoint"])
    }

    /// `armoury ledger record-restore --reason <reason>`.
    pub fn record_restore(&self, reason: &str) -> TestResult<Finished> {
        let args = ["record-restore", "--reason", reason];
        self.store.settings.ledger(&self.env, &args)
    }

    /// Waits until the ledger holds `count` checkpoints and the object store holds both objects of
    /// each; gives the checkpoints, which can be more than `count`.
    pub async fn sealed(&self, count: usize) -> TestResult<Vec<Sealed>> {
        wait_sealed(&self.store, &self.server, count).await
    }

    /// The verification report of an answer with status 200.
    pub fn verification(&self) -> TestResult<Value> {
        verification(&self.server, &self.auditor)
    }

    /// Polls the health report until it has the warning `checkpoint` (`expected`) or has it no
    /// longer; gives the last message seen, or an error after `SEALS_WITHIN`.
    pub fn checkpoint_warning_becomes(&self, expected: bool) -> TestResult<Option<String>> {
        let mut message = None;
        let reached = becomes_true(SEALS_WITHIN, || {
            message = checkpoint_warning(&self.server, &self.auditor)?;
            Ok(message.is_some() == expected)
        })?;
        if reached {
            return Ok(message);
        }
        Err(format!(
            "the health warning `checkpoint` stays {message:?} for {SEALS_WITHIN:?}:\n{}",
            self.server.log()
        )
        .into())
    }

    /// Appends `facts` entries as the application login.
    pub async fn add_facts(&self, facts: i64) -> TestResult {
        let mut app = self.store.database.application().await?;
        for n in 0..facts {
            append(&mut app, &Entry::fact("fact:test", json!({ "n": n }))).await?;
        }
        Ok(())
    }

    /// `facts` more entries and one more checkpoint of them, through `armoury ledger checkpoint`;
    /// gives all `count` checkpoints.
    pub async fn seal(&self, facts: i64, count: usize) -> TestResult<Vec<Sealed>> {
        self.add_facts(facts).await?;
        let run = self.checkpoint()?;
        assert_eq!(run.code, Some(0), "ledger checkpoint:\n{}", run.output);
        let sealed = self.sealed(count).await?;
        assert_eq!(sealed.len(), count, "{sealed:?}");
        Ok(sealed)
    }

    /// Asserts a `broken` report whose first broken entry is at `seq`, for a reason that holds
    /// `reason`; gives the report.
    pub fn assert_broken(&self, seq: i64, reason: &str, what: &str) -> TestResult<Value> {
        let report = self.verification()?;
        assert_eq!(report["status"], "broken", "{what}: {report}");
        assert_eq!(report["first_broken"]["seq"], seq, "{what}: {report}");
        let given = report["first_broken"]["reason"]
            .as_str()
            .unwrap_or_default();
        assert!(given.contains(reason), "{what}: {report}");
        Ok(report)
    }
}

fn owned(settings: &[(&'static str, String)]) -> Env {
    let set = |(name, value): &(&'static str, String)| (*name, Some(value.clone()));
    settings.iter().map(set).collect()
}
