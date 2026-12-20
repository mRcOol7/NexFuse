//! Session token binding, replay protection, and path health tracking (no custom cryptography).

use crate::NexFuseError;
use std::collections::{HashSet, VecDeque};
use uuid::Uuid;

/// Generates a fresh cryptographically-backed random UUIDv4 session token using `uuid` (`getrandom`).
pub fn new_session_token() -> String {
    format!("{}-{}", Uuid::new_v4().simple(), Uuid::new_v4().simple())
}

/// Generates a fresh nonce for `PATH_JOIN` replay protection.
pub fn new_nonce() -> String {
    Uuid::new_v4().simple().to_string()
}

/// Constant-time comparison for session tokens / digests.
pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

/// Bounded replay-protection tracker that rejects previously seen `PATH_JOIN` nonces.
#[derive(Debug)]
pub struct ReplayGuard {
    capacity: usize,
    seen: HashSet<String>,
    order: VecDeque<String>,
}

impl ReplayGuard {
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity: capacity.max(16),
            seen: HashSet::new(),
            order: VecDeque::new(),
        }
    }

    /// Returns `Ok(())` if `nonce` is fresh and records it; returns `Err` on replay or empty nonce.
    pub fn check_and_record(&mut self, nonce: &str) -> Result<(), NexFuseError> {
        if nonce.len() < 16 {
            return Err(NexFuseError::Protocol("nonce too short".into()));
        }
        if self.seen.contains(nonce) {
            return Err(NexFuseError::Rejected(
                "replayed PATH_JOIN nonce detected".into(),
            ));
        }
        if self.order.len() >= self.capacity {
            if let Some(oldest) = self.order.pop_front() {
                self.seen.remove(&oldest);
            }
        }
        let owned = nonce.to_string();
        self.order.push_back(owned.clone());
        self.seen.insert(owned);
        Ok(())
    }
}

/// Health state of a single authenticated path within a multipath session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathHealthState {
    Connecting,
    Healthy,
    Degraded,
    Disconnected,
    Closed,
}

/// Tracks heartbeat freshness and failure counters for one session path.
#[derive(Debug, Clone)]
pub struct PathHealth {
    pub path_id: String,
    pub state: PathHealthState,
    pub last_heartbeat_ms: u64,
    pub rtt_ms: f64,
    pub consecutive_failures: u32,
}

impl PathHealth {
    pub fn new(path_id: impl Into<String>, now_ms: u64) -> Self {
        Self {
            path_id: path_id.into(),
            state: PathHealthState::Healthy,
            last_heartbeat_ms: now_ms,
            rtt_ms: 0.0,
            consecutive_failures: 0,
        }
    }

    pub fn record_heartbeat_ack(&mut self, now_ms: u64, sent_ms: u64) {
        self.last_heartbeat_ms = now_ms;
        let sample = now_ms.saturating_sub(sent_ms) as f64;
        self.rtt_ms = if self.rtt_ms == 0.0 {
            sample
        } else {
            self.rtt_ms * 0.7 + sample * 0.3
        };
        self.consecutive_failures = 0;
        self.state = PathHealthState::Healthy;
    }

    pub fn check_timeout(&mut self, now_ms: u64, timeout_ms: u64) -> PathHealthState {
        if self.state == PathHealthState::Closed || self.state == PathHealthState::Disconnected {
            return self.state;
        }
        if now_ms.saturating_sub(self.last_heartbeat_ms) >= timeout_ms {
            self.consecutive_failures = self.consecutive_failures.saturating_add(1);
            self.state = if self.consecutive_failures >= 3 {
                PathHealthState::Disconnected
            } else {
                PathHealthState::Degraded
            };
        }
        self.state
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replay_guard_rejects_duplicate_and_short_nonces() {
        let mut guard = ReplayGuard::new(32);
        assert!(guard.check_and_record("short").is_err());
        let n1 = new_nonce();
        assert!(guard.check_and_record(&n1).is_ok());
        assert!(guard.check_and_record(&n1).is_err());
    }

    #[test]
    fn constant_time_eq_works() {
        assert!(constant_time_eq(b"abcdef", b"abcdef"));
        assert!(!constant_time_eq(b"abcdef", b"abcdeg"));
        assert!(!constant_time_eq(b"abc", b"abcd"));
    }

    #[test]
    fn path_health_tracks_rtt_and_timeout() {
        let mut ph = PathHealth::new("eth0", 100);
        ph.record_heartbeat_ack(120, 100);
        assert_eq!(ph.state, PathHealthState::Healthy);
        assert!((ph.rtt_ms - 20.0).abs() < 1e-6);
        assert_eq!(
            ph.check_timeout(120 + 5000, 3000),
            PathHealthState::Degraded
        );
        ph.check_timeout(120 + 6000, 3000);
        assert_eq!(
            ph.check_timeout(120 + 7000, 3000),
            PathHealthState::Disconnected
        );
    }
}
