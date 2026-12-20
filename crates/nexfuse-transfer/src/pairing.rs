//! Secure device pairing (transcript-bound 6-digit SAS code) and persistent trusted-device store.
//! Uses BLAKE3 strictly for SAS transcript derivation (never as an encryption key or custom crypto).

use nexfuse_core::session::constant_time_eq;
use nexfuse_core::NexFuseError;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::time::{Duration, Instant};

/// Derives a transcript-bound 6-digit Short Authentication String (SAS) from both peers'
/// certificate fingerprints and fresh session nonces. Symmetric across both endpoints.
pub fn derive_sas_code(fp_a: &str, fp_b: &str, nonce_a: &str, nonce_b: &str) -> String {
    let mut parts = [
        (fp_a.trim().to_ascii_lowercase(), nonce_a.trim().to_string()),
        (fp_b.trim().to_ascii_lowercase(), nonce_b.trim().to_string()),
    ];
    parts.sort();
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"nexfuse-sas-v1");
    for (fp, n) in &parts {
        hasher.update(fp.as_bytes());
        hasher.update(&[0]);
        hasher.update(n.as_bytes());
        hasher.update(&[0]);
    }
    let digest = hasher.finalize();
    let b = digest.as_bytes();
    let num = u32::from_be_bytes([b[0], b[1], b[2], b[3]]) % 1_000_000;
    format!("{num:06}")
}

/// Pairing lifecycle state machine with timeout, cancellation, and attempt rate limiting.
pub struct PairingSession {
    pub expected_sas: String,
    pub peer_fingerprint: String,
    expires_at: Instant,
    attempts: u32,
    max_attempts: u32,
    pub confirmed: bool,
    pub cancelled: bool,
}

impl PairingSession {
    pub fn new(
        local_fp: &str,
        peer_fp: &str,
        local_nonce: &str,
        peer_nonce: &str,
        ttl: Duration,
    ) -> Self {
        Self {
            expected_sas: derive_sas_code(local_fp, peer_fp, local_nonce, peer_nonce),
            peer_fingerprint: peer_fp.trim().to_ascii_lowercase(),
            expires_at: Instant::now() + ttl,
            attempts: 0,
            max_attempts: 3,
            confirmed: false,
            cancelled: false,
        }
    }

    /// Confirms that the user verified the matching 6-digit SAS code before expiry/rate limit.
    pub fn confirm(&mut self, entered_sas: &str, now: Instant) -> Result<(), NexFuseError> {
        if self.cancelled {
            return Err(NexFuseError::Rejected("pairing session cancelled".into()));
        }
        if now >= self.expires_at {
            return Err(NexFuseError::Rejected("pairing session expired".into()));
        }
        if self.attempts >= self.max_attempts {
            return Err(NexFuseError::Rejected(
                "pairing attempt limit exceeded".into(),
            ));
        }
        self.attempts += 1;
        if !constant_time_eq(self.expected_sas.as_bytes(), entered_sas.trim().as_bytes()) {
            return Err(NexFuseError::Rejected(
                "SAS verification code mismatch".into(),
            ));
        }
        self.confirmed = true;
        Ok(())
    }

    pub fn cancel(&mut self) {
        self.cancelled = true;
    }
}

/// Record stored inside the SQLite trusted-device store (never stores private keys).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrustedDeviceRecord {
    pub device_id: String,
    pub display_name: String,
    pub fingerprint_sha256: String,
    pub revoked: bool,
    pub blocked: bool,
    pub paired_at_ms: i64,
}

fn db_err(e: rusqlite::Error) -> NexFuseError {
    NexFuseError::Protocol(format!("trust store error: {e}"))
}

/// Persistent SQLite store for trusted, revoked, and blocked peers.
pub struct TrustedDeviceStore {
    conn: Connection,
}

impl TrustedDeviceStore {
    pub fn open(path: &Path) -> Result<Self, NexFuseError> {
        let conn = Connection::open(path).map_err(db_err)?;
        Self::init(conn)
    }

    pub fn open_in_memory() -> Result<Self, NexFuseError> {
        let conn = Connection::open_in_memory().map_err(db_err)?;
        Self::init(conn)
    }

    fn init(conn: Connection) -> Result<Self, NexFuseError> {
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = FULL;
             PRAGMA busy_timeout = 5000;
             CREATE TABLE IF NOT EXISTS trusted_devices (
                 device_id TEXT PRIMARY KEY,
                 display_name TEXT NOT NULL,
                 fingerprint_sha256 TEXT NOT NULL,
                 revoked INTEGER NOT NULL DEFAULT 0,
                 blocked INTEGER NOT NULL DEFAULT 0,
                 paired_at_ms INTEGER NOT NULL
             );",
        )
        .map_err(db_err)?;
        Ok(Self { conn })
    }

    pub fn upsert_trusted(
        &self,
        device_id: &str,
        display_name: &str,
        fingerprint_sha256: &str,
        paired_at_ms: i64,
    ) -> Result<(), NexFuseError> {
        let fp = fingerprint_sha256.trim().to_ascii_lowercase();
        self.conn
            .execute(
                "INSERT INTO trusted_devices (device_id, display_name, fingerprint_sha256, revoked, blocked, paired_at_ms)
                 VALUES (?1, ?2, ?3, 0, 0, ?4)
                 ON CONFLICT(device_id) DO UPDATE SET
                   display_name = excluded.display_name,
                   fingerprint_sha256 = excluded.fingerprint_sha256,
                   revoked = 0,
                   blocked = 0,
                   paired_at_ms = excluded.paired_at_ms",
                params![device_id, display_name, fp, paired_at_ms],
            )
            .map_err(db_err)?;
        Ok(())
    }

    pub fn set_revoked(&self, device_id: &str, revoked: bool) -> Result<(), NexFuseError> {
        self.conn
            .execute(
                "UPDATE trusted_devices SET revoked = ?2 WHERE device_id = ?1",
                params![device_id, i64::from(revoked)],
            )
            .map_err(db_err)?;
        Ok(())
    }

    pub fn set_blocked(&self, device_id: &str, blocked: bool) -> Result<(), NexFuseError> {
        self.conn
            .execute(
                "UPDATE trusted_devices SET blocked = ?2 WHERE device_id = ?1",
                params![device_id, i64::from(blocked)],
            )
            .map_err(db_err)?;
        Ok(())
    }

    pub fn remove(&self, device_id: &str) -> Result<(), NexFuseError> {
        self.conn
            .execute(
                "DELETE FROM trusted_devices WHERE device_id = ?1",
                params![device_id],
            )
            .map_err(db_err)?;
        Ok(())
    }

    pub fn list(&self) -> Result<Vec<TrustedDeviceRecord>, NexFuseError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT device_id, display_name, fingerprint_sha256, revoked, blocked, paired_at_ms
                 FROM trusted_devices ORDER BY paired_at_ms DESC",
            )
            .map_err(db_err)?;
        let rows = stmt
            .query_map([], |r| {
                Ok(TrustedDeviceRecord {
                    device_id: r.get(0)?,
                    display_name: r.get(1)?,
                    fingerprint_sha256: r.get(2)?,
                    revoked: r.get::<_, i64>(3)? != 0,
                    blocked: r.get::<_, i64>(4)? != 0,
                    paired_at_ms: r.get(5)?,
                })
            })
            .map_err(db_err)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(db_err)?);
        }
        Ok(out)
    }

    /// Validates a peer presenting `presented_fp` against the persistent trust store.
    pub fn verify_peer(&self, device_id: &str, presented_fp: &str) -> Result<(), NexFuseError> {
        let row: Option<(String, i64, i64)> = self
            .conn
            .query_row(
                "SELECT fingerprint_sha256, revoked, blocked FROM trusted_devices WHERE device_id = ?1",
                params![device_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()
            .map_err(db_err)?;
        match row {
            None => Err(NexFuseError::Rejected(
                "device is not paired/trusted".into(),
            )),
            Some((_, _, 1)) => Err(NexFuseError::Rejected("device is blocked".into())),
            Some((_, 1, _)) => Err(NexFuseError::Rejected("device trust is revoked".into())),
            Some((pinned, _, _)) => {
                let norm = presented_fp.trim().to_ascii_lowercase();
                if constant_time_eq(pinned.as_bytes(), norm.as_bytes()) {
                    Ok(())
                } else {
                    Err(NexFuseError::Tls(
                        "device fingerprint changed — explicit re-pairing required".into(),
                    ))
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sas_code_is_symmetric_and_6_digits() {
        let a = derive_sas_code("aaa", "bbb", "n1", "n2");
        let b = derive_sas_code("bbb", "aaa", "n2", "n1");
        assert_eq!(a, b);
        assert_eq!(a.len(), 6);
        assert!(a.chars().all(|c| c.is_ascii_digit()));
    }

    #[test]
    fn pairing_enforces_match_expiry_cancel_and_rate_limit() {
        let mut s = PairingSession::new("aaa", "bbb", "n1", "n2", Duration::from_secs(30));
        let now = Instant::now();
        assert!(s.confirm("000000", now).is_err());
        let code = s.expected_sas.clone();
        assert!(s.confirm(&code, now + Duration::from_secs(31)).is_err());
        assert!(s.confirm(&code, now).is_ok());

        let mut s2 = PairingSession::new("aaa", "bbb", "n1", "n2", Duration::from_secs(30));
        assert!(s2.confirm("111111", now).is_err());
        assert!(s2.confirm("222222", now).is_err());
        assert!(s2.confirm("333333", now).is_err());
        assert!(s2.confirm(&s2.expected_sas.clone(), now).is_err());
    }

    #[test]
    fn trust_store_handles_pinning_revocation_blocking_and_changed_fp() {
        let store = TrustedDeviceStore::open_in_memory().unwrap();
        store.upsert_trusted("dev-b", "Nitro", "fp1", 100).unwrap();
        store.verify_peer("dev-b", "fp1").unwrap();
        assert!(store.verify_peer("dev-b", "fp2").is_err());
        store.set_revoked("dev-b", true).unwrap();
        assert!(store.verify_peer("dev-b", "fp1").is_err());
        store.upsert_trusted("dev-b", "Nitro", "fp2", 200).unwrap();
        store.verify_peer("dev-b", "fp2").unwrap();
        store.set_blocked("dev-b", true).unwrap();
        assert!(store.verify_peer("dev-b", "fp2").is_err());
    }
}
