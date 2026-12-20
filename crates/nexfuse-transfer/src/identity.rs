//! Persistent device TLS identity stored outside SQLite (never logged, never stored in DB).
//! NOTE: On Windows production releases, migrate key-at-rest protection to OS DPAPI / Credential Manager.

use crate::tls::cert_fingerprint_sha256;
use nexfuse_core::session::constant_time_eq;
use nexfuse_core::NexFuseError;
use rcgen::generate_simple_self_signed;
use std::fs;
use std::path::Path;

/// Persistent X.509 device identity with stable SHA-256 fingerprint across restarts.
#[derive(Debug, Clone)]
pub struct DeviceIdentity {
    pub cert_der: Vec<u8>,
    pub key_der: Vec<u8>,
    pub fingerprint_sha256: String,
}

impl DeviceIdentity {
    /// Loads an existing identity from `dir` or generates and persists a new one.
    /// Private key bytes are never written to SQLite or tracing logs.
    pub fn load_or_create(
        dir: &Path,
        subject_alt_names: Vec<String>,
    ) -> Result<Self, NexFuseError> {
        let cert_path = dir.join("device_cert.der");
        let key_path = dir.join("device_key.der");
        if cert_path.exists() && key_path.exists() {
            let cert_der = fs::read(&cert_path)?;
            let key_der = fs::read(&key_path)?;
            let fingerprint_sha256 = cert_fingerprint_sha256(&cert_der);
            return Ok(Self {
                cert_der,
                key_der,
                fingerprint_sha256,
            });
        }
        fs::create_dir_all(dir)?;
        let certified = generate_simple_self_signed(subject_alt_names)
            .map_err(|e| NexFuseError::Tls(format!("generate persistent identity: {e}")))?;
        let cert_der = certified.cert.der().to_vec();
        let key_der = certified.key_pair.serialize_der();
        let fingerprint_sha256 = cert_fingerprint_sha256(&cert_der);
        fs::write(&cert_path, &cert_der)?;
        fs::write(&key_path, &key_der)?;
        Ok(Self {
            cert_der,
            key_der,
            fingerprint_sha256,
        })
    }
}

/// Verifies a presented peer fingerprint against a pinned trusted record (constant-time).
pub fn verify_trusted_peer(
    pinned_fingerprint: &str,
    presented_fingerprint: &str,
    revoked: bool,
) -> Result<(), NexFuseError> {
    if revoked {
        return Err(NexFuseError::Rejected("trusted peer is revoked".into()));
    }
    let a = pinned_fingerprint.trim().to_ascii_lowercase();
    let b = presented_fingerprint.trim().to_ascii_lowercase();
    if !constant_time_eq(a.as_bytes(), b.as_bytes()) {
        return Err(NexFuseError::Tls(
            "peer certificate fingerprint changed — explicit re-pairing required".into(),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    #[test]
    fn persistent_identity_is_stable_across_reloads() {
        let dir = std::env::temp_dir().join(format!("nexfuse_id_{}", Uuid::new_v4()));
        let id1 = DeviceIdentity::load_or_create(&dir, vec!["localhost".into()]).unwrap();
        let id2 = DeviceIdentity::load_or_create(&dir, vec!["localhost".into()]).unwrap();
        assert_eq!(id1.fingerprint_sha256, id2.fingerprint_sha256);
        verify_trusted_peer(&id1.fingerprint_sha256, &id2.fingerprint_sha256, false).unwrap();
        assert!(
            verify_trusted_peer(&id1.fingerprint_sha256, &id2.fingerprint_sha256, true).is_err()
        );
        assert!(verify_trusted_peer(&id1.fingerprint_sha256, &"0".repeat(64), false).is_err());
        let _ = fs::remove_dir_all(&dir);
    }
}
