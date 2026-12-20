//! Authenticated TLS helpers using `rustls` and SHA-256 certificate fingerprint pinning.

use nexfuse_core::{hex_encode, NexFuseError};
use rcgen::generate_simple_self_signed;
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::{
    aws_lc_rs::default_provider, verify_tls12_signature, verify_tls13_signature, CryptoProvider,
};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer, ServerName, UnixTime};
use rustls::{
    ClientConfig, DigitallySignedStruct, Error as RustlsError, ServerConfig, SignatureScheme,
};
use sha2::{Digest, Sha256};
use std::sync::Arc;

/// Computes the lowercase hex SHA-256 fingerprint of a DER-encoded X.509 certificate.
pub fn cert_fingerprint_sha256(cert_der: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(cert_der);
    hex_encode(&hasher.finalize())
}

/// Generates an ephemeral self-signed server certificate and `rustls::ServerConfig`.
/// Returns `(config, sha256_fingerprint_hex)`.
pub fn generate_server_tls_config(
    subject_alt_names: Vec<String>,
) -> Result<(Arc<ServerConfig>, String), NexFuseError> {
    let certified = generate_simple_self_signed(subject_alt_names)
        .map_err(|e| NexFuseError::Tls(format!("generate self-signed cert: {e}")))?;
    let cert_der = certified.cert.der().to_vec();
    let fingerprint = cert_fingerprint_sha256(&cert_der);
    let key_der = PrivatePkcs8KeyDer::from(certified.key_pair.serialize_der());

    let provider = Arc::new(default_provider());
    let config = ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|e| NexFuseError::Tls(format!("tls protocol versions: {e}")))?
        .with_no_client_auth()
        .with_single_cert(
            vec![CertificateDer::from(cert_der)],
            PrivateKeyDer::Pkcs8(key_der),
        )
        .map_err(|e| NexFuseError::Tls(format!("build server config: {e}")))?;

    Ok((Arc::new(config), fingerprint))
}

/// Builds a `rustls::ClientConfig` that pins the exact expected SHA-256 certificate fingerprint.
/// Any mismatch or missing certificate is strictly rejected.
pub fn build_pinned_client_config(
    expected_fingerprint_hex: &str,
) -> Result<Arc<ClientConfig>, NexFuseError> {
    let normalized = expected_fingerprint_hex
        .trim()
        .to_ascii_lowercase()
        .replace(':', "");
    if normalized.len() != 64 || !normalized.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(NexFuseError::Tls(
            "expected SHA-256 fingerprint must be 64 hex characters".into(),
        ));
    }

    let provider = Arc::new(default_provider());
    let verifier = Arc::new(PinnedFingerprintVerifier {
        expected_sha256: normalized,
        provider: Arc::clone(&provider),
    });

    let config = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|e| NexFuseError::Tls(format!("tls protocol versions: {e}")))?
        .dangerous()
        .with_custom_certificate_verifier(verifier)
        .with_no_client_auth();

    Ok(Arc::new(config))
}

#[derive(Debug)]
struct PinnedFingerprintVerifier {
    expected_sha256: String,
    provider: Arc<CryptoProvider>,
}

impl ServerCertVerifier for PinnedFingerprintVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, RustlsError> {
        let actual = cert_fingerprint_sha256(end_entity.as_ref());
        let eq = constant_time_eq_bytes(actual.as_bytes(), self.expected_sha256.as_bytes());
        if eq {
            Ok(ServerCertVerified::assertion())
        } else {
            Err(RustlsError::General(format!(
                "certificate fingerprint mismatch: expected {}, got {actual}",
                self.expected_sha256
            )))
        }
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, RustlsError> {
        verify_tls12_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, RustlsError> {
        verify_tls13_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider
            .signature_verification_algorithms
            .supported_schemes()
    }
}

/// Constant-time equality comparison for fixed-length digest strings.
fn constant_time_eq_bytes(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}
