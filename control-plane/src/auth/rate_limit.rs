//! Sign-in rate limits: failures per username (then a block) and attempts per peer address.

use std::{
    collections::{HashMap, VecDeque},
    net::IpAddr,
    time::{Duration, Instant},
};

/// The Helm values `global.auth.signInLimits`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    pub username_failures: usize,
    pub username_window: Duration,
    pub username_block: Duration,
    pub address_attempts: usize,
    pub address_window: Duration,
}

/// Recent failures of one username and the end of its block.
#[derive(Debug, Default)]
struct Failures {
    times: VecDeque<Instant>,
    blocked_until: Option<Instant>,
}

/// The limiter state; callers pass the clock, so tests need no sleep.
// ponytail: in process memory, so one replica only and a restart resets it. Upgrade path: a Postgres table.
#[derive(Debug)]
pub struct Limiter {
    limits: Limits,
    usernames: HashMap<String, Failures>,
    addresses: HashMap<IpAddr, VecDeque<Instant>>,
    prune_above: usize,
}

/// Prune only when the maps have grown past this many keys since the last prune (amortised O(1)).
const MIN_PRUNE_KEYS: usize = 1024;

impl Limiter {
    pub fn new(limits: Limits) -> Self {
        Self {
            limits,
            usernames: HashMap::new(),
            addresses: HashMap::new(),
            prune_above: MIN_PRUNE_KEYS,
        }
    }

    /// True when `address` may try; an admitted attempt counts, a refused one does not.
    pub fn admit_address(&mut self, address: IpAddr, now: Instant) -> bool {
        self.prune_if_large(now);
        let window = self.limits.address_window;
        let attempts = self.addresses.entry(address).or_default();
        drop_older_than(attempts, now, window);
        if attempts.len() >= self.limits.address_attempts {
            return false;
        }
        attempts.push_back(now);
        true
    }

    /// True while `username` is blocked after too many failures.
    pub fn username_blocked(&mut self, username: &str, now: Instant) -> bool {
        let Some(failures) = self.usernames.get_mut(username) else {
            return false;
        };
        match failures.blocked_until {
            Some(until) if now < until => true,
            Some(_) => {
                self.usernames.remove(username);
                false
            }
            None => false,
        }
    }

    /// Counts one failure; the failure that reaches the limit starts the block.
    pub fn record_failure(&mut self, username: &str, now: Instant) {
        let limits = self.limits;
        let failures = self.usernames.entry(username.to_owned()).or_default();
        drop_older_than(&mut failures.times, now, limits.username_window);
        failures.times.push_back(now);
        if failures.times.len() >= limits.username_failures {
            failures.times.clear();
            failures.blocked_until = Some(now + limits.username_block);
        }
    }

    pub fn record_success(&mut self, username: &str) {
        self.usernames.remove(username);
    }

    fn prune_if_large(&mut self, now: Instant) {
        if self.usernames.len() + self.addresses.len() <= self.prune_above {
            return;
        }
        let limits = self.limits;
        self.addresses.retain(|_, attempts| {
            drop_older_than(attempts, now, limits.address_window);
            !attempts.is_empty()
        });
        self.usernames.retain(|_, failures| {
            drop_older_than(&mut failures.times, now, limits.username_window);
            failures.blocked_until.is_some_and(|until| now < until) || !failures.times.is_empty()
        });
        self.prune_above = MIN_PRUNE_KEYS.max(2 * (self.usernames.len() + self.addresses.len()));
    }
}

fn drop_older_than(times: &mut VecDeque<Instant>, now: Instant, window: Duration) {
    while times
        .front()
        .is_some_and(|time| now.duration_since(*time) >= window)
    {
        times.pop_front();
    }
}

#[cfg(test)]
mod tests {
    use std::net::Ipv4Addr;

    use super::*;

    const MINUTE: Duration = Duration::from_secs(60);
    const ADDRESS: IpAddr = IpAddr::V4(Ipv4Addr::LOCALHOST);

    fn limiter() -> Limiter {
        Limiter::new(Limits {
            username_failures: 5,
            username_window: 15 * MINUTE,
            // Longer than the window, so the tests tell the two settings apart.
            username_block: 30 * MINUTE,
            address_attempts: 20,
            address_window: 15 * MINUTE,
        })
    }

    #[test]
    fn the_fifth_failure_blocks_the_username_for_the_block_time() {
        let (mut limiter, start) = (limiter(), Instant::now());
        for _ in 0..4 {
            limiter.record_failure("admin", start);
        }
        assert!(!limiter.username_blocked("admin", start));
        let fifth = start + MINUTE;
        limiter.record_failure("admin", fifth);
        assert!(limiter.username_blocked("admin", fifth));
        assert!(limiter.username_blocked("admin", fifth + 30 * MINUTE - Duration::from_secs(1)));
        assert!(!limiter.username_blocked("other", fifth));
        assert!(!limiter.username_blocked("admin", fifth + 30 * MINUTE));
        // The block ended, so the count starts again.
        limiter.record_failure("admin", fifth + 30 * MINUTE);
        assert!(!limiter.username_blocked("admin", fifth + 30 * MINUTE));
    }

    #[test]
    fn failures_older_than_the_window_do_not_count() {
        let (mut limiter, start) = (limiter(), Instant::now());
        for _ in 0..4 {
            limiter.record_failure("admin", start);
        }
        let later = start + 15 * MINUTE;
        limiter.record_failure("admin", later);
        assert!(!limiter.username_blocked("admin", later));
    }

    #[test]
    fn a_success_resets_the_failures() {
        let (mut limiter, now) = (limiter(), Instant::now());
        for _ in 0..4 {
            limiter.record_failure("admin", now);
        }
        limiter.record_success("admin");
        limiter.record_failure("admin", now);
        assert!(!limiter.username_blocked("admin", now));
    }

    #[test]
    fn the_address_limit_has_a_sliding_window_and_refusals_do_not_count() {
        let (mut limiter, start) = (limiter(), Instant::now());
        for second in 0..20 {
            assert!(limiter.admit_address(ADDRESS, start + Duration::from_secs(second)));
        }
        let other = IpAddr::V4(Ipv4Addr::new(192, 0, 2, 1));
        assert!(limiter.admit_address(other, start + MINUTE));
        // Refused many times: if refusals counted, the slot that the first attempt frees at minute
        // 15 would already be taken.
        for _ in 0..50 {
            assert!(!limiter.admit_address(ADDRESS, start + 14 * MINUTE));
        }
        assert!(limiter.admit_address(ADDRESS, start + 15 * MINUTE));
        assert!(!limiter.admit_address(ADDRESS, start + 15 * MINUTE));
    }

    #[test]
    fn pruning_forgets_only_expired_keys() {
        let (mut limiter, start) = (limiter(), Instant::now());
        for index in 0..=MIN_PRUNE_KEYS {
            limiter.record_failure(&format!("user-{index}"), start);
        }
        for _ in 0..5 {
            limiter.record_failure("blocked", start + MINUTE);
        }
        let later = start + 15 * MINUTE;
        assert!(limiter.admit_address(ADDRESS, later));
        assert_eq!(
            limiter.usernames.len(),
            1,
            "only the blocked username stays"
        );
        assert!(limiter.username_blocked("blocked", later));
    }
}
