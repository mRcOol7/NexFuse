//! Persistent device TLS identity protected at rest via Windows DPAPI (current-user scope).
//! Private key bytes are never written to SQLite or tracing logs, and decryption failures
//! fail closed instead of silently generating a replacement identity.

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
    pub key_protected_at_rest: bool,
}

#[cfg(target_os = "windows")]
#[allow(unsafe_code)]
fn dpapi_protect(plaintext: &[u8]) -> Result<Vec<u8>, NexFuseError> {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CryptProtectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    let in_blob = CRYPT_INTEGER_BLOB {
        cbData: plaintext.len() as u32,
        pbData: plaintext.as_ptr() as *mut u8,
    };
    let mut out_blob = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: std::ptr::null_mut(),
    };
    let ok = unsafe {
        CryptProtectData(
            &in_blob,
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out_blob,
        )
    };
    if ok == 0 {
        return Err(NexFuseError::Tls(format!(
            "DPAPI CryptProtectData failed: {}",
            std::io::Error::last_os_error()
        )));
    }
    let slice = unsafe { std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize) };
    let protected = slice.to_vec();
    unsafe {
        LocalFree(out_blob.pbData as *mut core::ffi::c_void);
    }
    Ok(protected)
}

#[cfg(target_os = "windows")]
#[allow(unsafe_code)]
fn dpapi_unprotect(ciphertext: &[u8]) -> Result<Vec<u8>, NexFuseError> {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    let in_blob = CRYPT_INTEGER_BLOB {
        cbData: ciphertext.len() as u32,
        pbData: ciphertext.as_ptr() as *mut u8,
    };
    let mut out_blob = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: std::ptr::null_mut(),
    };
    let ok = unsafe {
        CryptUnprotectData(
            &in_blob,
            std::ptr::null_mut(),
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out_blob,
        )
    };
    if ok == 0 {
        return Err(NexFuseError::Tls(format!(
            "DPAPI CryptUnprotectData failed (refusing silent identity reset): {}",
            std::io::Error::last_os_error()
        )));
    }
    let slice = unsafe { std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize) };
    let plaintext = slice.to_vec();
    unsafe {
        LocalFree(out_blob.pbData as *mut core::ffi::c_void);
    }
    Ok(plaintext)
}

#[cfg(not(target_os = "windows"))]
fn dpapi_protect(plaintext: &[u8]) -> Result<Vec<u8>, NexFuseError> {
    Ok(plaintext.to_vec())
}

#[cfg(not(target_os = "windows"))]
fn dpapi_unprotect(ciphertext: &[u8]) -> Result<Vec<u8>, NexFuseError> {
    Ok(ciphertext.to_vec())
}

impl DeviceIdentity {
    /// Loads an existing identity from `dir` (migrating legacy plaintext `device_key.der` to
    /// DPAPI-protected `device_key.dpapi` on Windows) or creates a new protected identity.
    /// Fails closed on corrupted/undecryptable key material — never silently replaces identity.
    pub fn load_or_create(
        dir: &Path,
        subject_alt_names: Vec<String>,
    ) -> Result<Self, NexFuseError> {
        let cert_path = dir.join("device_cert.der");
        let dpapi_key_path = dir.join("device_key.dpapi");
        let legacy_key_path = dir.join("device_key.der");
        let is_win = cfg!(target_os = "windows");

        if cert_path.exists() && dpapi_key_path.exists() {
            let cert_der = fs::read(&cert_path)?;
            let protected = fs::read(&dpapi_key_path)?;
            let key_der = dpapi_unprotect(&protected)?;
            let fingerprint_sha256 = cert_fingerprint_sha256(&cert_der);
            return Ok(Self {
                cert_der,
                key_der,
                fingerprint_sha256,
                key_protected_at_rest: is_win,
            });
        }

        // Seamless migration from legacy plaintext key if present.
        if cert_path.exists() && legacy_key_path.exists() {
            let cert_der = fs::read(&cert_path)?;
            let key_der = fs::read(&legacy_key_path)?;
            let protected = dpapi_protect(&key_der)?;
            fs::write(&dpapi_key_path, &protected)?;
            let _ = fs::remove_file(&legacy_key_path);
            let fingerprint_sha256 = cert_fingerprint_sha256(&cert_der);
            return Ok(Self {
                cert_der,
                key_der,
                fingerprint_sha256,
                key_protected_at_rest: is_win,
            });
        }

        // If cert exists without any key file, fail closed rather than silently rotating identity.
        if cert_path.exists() {
            return Err(NexFuseError::Tls(
                "certificate exists but private key is missing (refusing silent identity reset)"
                    .into(),
            ));
        }

        fs::create_dir_all(dir)?;
        let certified = generate_simple_self_signed(subject_alt_names)
            .map_err(|e| NexFuseError::Tls(format!("generate persistent identity: {e}")))?;
        let cert_der = certified.cert.der().to_vec();
        let key_der = certified.key_pair.serialize_der();
        let protected = dpapi_protect(&key_der)?;
        let fingerprint_sha256 = cert_fingerprint_sha256(&cert_der);
        fs::write(&cert_path, &cert_der)?;
        fs::write(&dpapi_key_path, &protected)?;
        Ok(Self {
            cert_der,
            key_der,
            fingerprint_sha256,
            key_protected_at_rest: is_win,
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
    fn dpapi_identity_persists_and_fails_closed_on_corruption() {
        let dir = std::env::temp_dir().join(format!("nexfuse_dpapi_{}", Uuid::new_v4()));
        let id1 = DeviceIdentity::load_or_create(&dir, vec!["localhost".into()]).unwrap();
        let id2 = DeviceIdentity::load_or_create(&dir, vec!["localhost".into()]).unwrap();
        assert_eq!(id1.fingerprint_sha256, id2.fingerprint_sha256);
        assert_eq!(id1.key_der, id2.key_der);
        assert!(dir.join("device_key.dpapi").exists());
        assert!(!dir.join("device_key.der").exists());

        #[cfg(target_os = "windows")]
        {
            assert!(id1.key_protected_at_rest);
            // Ciphertext at rest must differ from plaintext DER.
            let on_disk = fs::read(dir.join("device_key.dpapi")).unwrap();
            assert_ne!(on_disk, id1.key_der);
            // Corrupt protected key -> MUST fail closed (never silently regenerate!).
            fs::write(dir.join("device_key.dpapi"), b"corrupted-dpapi-blob").unwrap();
            assert!(DeviceIdentity::load_or_create(&dir, vec!["localhost".into()]).is_err());
        }

        verify_trusted_peer(&id1.fingerprint_sha256, &id2.fingerprint_sha256, false).unwrap();
        assert!(
            verify_trusted_peer(&id1.fingerprint_sha256, &id2.fingerprint_sha256, true).is_err()
        );
        assert!(verify_trusted_peer(&id1.fingerprint_sha256, &"0".repeat(64), false).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn migrates_legacy_plaintext_key_to_dpapi() {
        let dir = std::env::temp_dir().join(format!("nexfuse_dpapi_mig_{}", Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let certified = generate_simple_self_signed(vec!["localhost".into()]).unwrap();
        let cert_der = certified.cert.der().to_vec();
        let key_der = certified.key_pair.serialize_der();
        let fp = cert_fingerprint_sha256(&cert_der);
        fs::write(dir.join("device_cert.der"), &cert_der).unwrap();
        fs::write(dir.join("device_key.der"), &key_der).unwrap();

        let migrated = DeviceIdentity::load_or_create(&dir, vec!["localhost".into()]).unwrap();
        assert_eq!(migrated.fingerprint_sha256, fp);
        assert_eq!(migrated.key_der, key_der);
        assert!(dir.join("device_key.dpapi").exists());
        assert!(!dir.join("device_key.der").exists());
        let _ = fs::remove_dir_all(&dir);
    }
}
