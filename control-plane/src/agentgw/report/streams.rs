//! The newest report stream of each cluster on either transport (Stories 3.3, 3.4): a new gRPC stream
//! or long-poll session ends the older one. Long-poll sessions live here between their requests.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Duration,
};

use tokio::time::Instant;
use uuid::Uuid;

/// Three missed heartbeats (one every 30 s) end a silent stream or session.
pub const SILENCE_LIMIT: Duration = Duration::from_secs(90);

/// The newest stream of each cluster, and the long-poll sessions.
#[derive(Clone, Debug, Default)]
pub struct Streams(Arc<Mutex<Registry>>);

#[derive(Debug, Default)]
struct Registry {
    opened: u64,
    newest: HashMap<Uuid, u64>,
    sessions: HashMap<Uuid, Session>,
}

/// One stream of a cluster, on either transport.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    cluster: Uuid,
    id: u64,
}

/// A long-poll session and the time of its last request.
#[derive(Debug)]
struct Session {
    place: Place,
    last: Instant,
}

/// A gRPC stream's place; dropping it forgets the stream if it is still the newest.
pub struct Ticket {
    streams: Streams,
    place: Place,
}

/// Why a long-poll request has no live session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lost {
    /// Unknown (another cluster's, or from before a restart) or silent above `SILENCE_LIMIT`.
    Gone,
    /// A newer stream or session of the cluster replaced it.
    Replaced,
}

impl Registry {
    fn open(&mut self, cluster: Uuid) -> Place {
        self.opened += 1;
        self.newest.insert(cluster, self.opened);
        Place {
            cluster,
            id: self.opened,
        }
    }

    fn is_newest(&self, place: Place) -> bool {
        self.newest.get(&place.cluster) == Some(&place.id)
    }

    fn forget_place(&mut self, place: Place) {
        if self.is_newest(place) {
            self.newest.remove(&place.cluster);
        }
    }

    fn forget_session(&mut self, id: Uuid) {
        if let Some(session) = self.sessions.remove(&id) {
            self.forget_place(session.place);
        }
    }
}

impl Streams {
    fn registry(&self) -> MutexGuard<'_, Registry> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Makes a new gRPC stream of `cluster` the newest.
    pub fn open(&self, cluster: Uuid) -> Ticket {
        let place = self.registry().open(cluster);
        Ticket {
            streams: self.clone(),
            place,
        }
    }

    pub fn is_newest(&self, place: Place) -> bool {
        self.registry().is_newest(place)
    }

    /// Opens the long-poll session `id` of `cluster` at `now` as its newest stream.
    /// ponytail: silent sessions go here only, in a scan of all sessions under the lock (their count
    /// follows the snapshot rate); upgrade path: one session slot for each cluster.
    pub fn open_session(&self, id: Uuid, cluster: Uuid, now: Instant) -> Place {
        let mut registry = self.registry();
        let silent: Vec<Uuid> = (registry.sessions.iter())
            .filter(|(_, session)| now.duration_since(session.last) > SILENCE_LIMIT)
            .map(|(id, _)| *id)
            .collect();
        for id in silent {
            registry.forget_session(id);
        }
        let place = registry.open(cluster);
        registry.sessions.insert(id, Session { place, last: now });
        place
    }

    /// The live session `id` of `cluster` for a request at `now`.
    pub fn resume(&self, id: Uuid, cluster: Uuid, now: Instant) -> Result<Place, Lost> {
        let mut registry = self.registry();
        let Some(session) = registry.sessions.get_mut(&id) else {
            return Err(Lost::Gone);
        };
        // Another cluster's session is unknown to this one, and its owner keeps it.
        if session.place.cluster != cluster {
            return Err(Lost::Gone);
        }
        let (place, silent) = (session.place, now.duration_since(session.last));
        session.last = now;
        let lost = if silent > SILENCE_LIMIT {
            Lost::Gone
        } else if !registry.is_newest(place) {
            Lost::Replaced
        } else {
            return Ok(place);
        };
        registry.forget_session(id);
        Err(lost)
    }

    /// Ends the session `id` after a refused request: the agent starts a new one.
    pub fn end_session(&self, id: Uuid) {
        self.registry().forget_session(id);
    }
}

impl Ticket {
    pub fn place(&self) -> Place {
        self.place
    }

    pub fn newest(&self) -> bool {
        self.streams.is_newest(self.place)
    }
}

impl Drop for Ticket {
    fn drop(&mut self) {
        self.streams.registry().forget_place(self.place);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_newest_stream_wins_across_transports_and_a_silent_session_is_gone() {
        let (streams, cluster, other) = (Streams::default(), Uuid::nil(), Uuid::max());
        let start = Instant::now();
        let grpc = streams.open(cluster);
        let (first, second) = (Uuid::from_u128(1), Uuid::from_u128(2));
        let place = streams.open_session(first, cluster, start);
        assert!(!grpc.newest(), "a session ends the older gRPC stream");
        assert_eq!(streams.resume(first, cluster, start), Ok(place));
        assert_eq!(streams.resume(first, other, start), Err(Lost::Gone));
        assert_eq!(streams.resume(Uuid::max(), cluster, start), Err(Lost::Gone));

        streams.open_session(second, cluster, start);
        assert_eq!(streams.resume(first, cluster, start), Err(Lost::Replaced));
        assert_eq!(
            streams.resume(first, cluster, start),
            Err(Lost::Gone),
            "ended"
        );
        let newer = streams.open(cluster);
        assert_eq!(streams.resume(second, cluster, start), Err(Lost::Replaced));
        drop(grpc);
        assert!(newer.newest(), "an older ticket leaves the newest");

        let third = Uuid::from_u128(3);
        let third_place = streams.open_session(third, cluster, start);
        let late = start + SILENCE_LIMIT + Duration::from_millis(1);
        assert_eq!(streams.resume(third, cluster, late), Err(Lost::Gone));
        // The refusal ends it: the late request must not bring it back to life.
        assert_eq!(streams.resume(third, cluster, late), Err(Lost::Gone));
        assert!(!streams.is_newest(third_place));
    }

    #[test]
    fn a_new_session_forgets_the_silent_ones() {
        let (streams, start) = (Streams::default(), Instant::now());
        let (silent, live) = (Uuid::from_u128(1), Uuid::from_u128(2));
        streams.open_session(silent, Uuid::nil(), start);
        streams.open_session(live, Uuid::max(), start + SILENCE_LIMIT);
        let late = start + SILENCE_LIMIT + Duration::from_millis(1);
        streams.open_session(Uuid::from_u128(3), Uuid::from_u128(9), late);
        let sessions = &streams.registry().sessions;
        assert!(
            !sessions.contains_key(&silent),
            "the silent session is gone"
        );
        assert!(
            sessions.contains_key(&live),
            "a session within the limit stays"
        );
        assert_eq!(sessions.len(), 2);
    }

    #[test]
    fn each_request_of_a_session_starts_its_silence_again() {
        let (streams, start) = (Streams::default(), Instant::now());
        let (session, cluster) = (Uuid::from_u128(1), Uuid::nil());
        let place = streams.open_session(session, cluster, start);
        // Heartbeats well inside the limit keep it live past 90 s after it opened.
        let (second, third) = (Duration::from_secs(60), Duration::from_secs(120));
        assert_eq!(streams.resume(session, cluster, start + second), Ok(place));
        assert_eq!(streams.resume(session, cluster, start + third), Ok(place));
        // Another cluster's new session forgets only the silent ones.
        streams.open_session(Uuid::from_u128(2), Uuid::max(), start + third);
        assert!(streams.registry().sessions.contains_key(&session));
        assert!(streams.is_newest(place));
    }
}
