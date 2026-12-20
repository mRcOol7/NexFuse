//! Typed frontend-agnostic backend service contracts prepared for Phase 6 Tauri 2 IPC.
//! Keeps all business logic strictly independent of `clap` CLI parsing and React UI state.

use crate::{NexFuseError, TransferMode};
use serde::{Deserialize, Serialize};

/// Event emitted to the frontend over Tauri IPC (bounded progress snapshots, zero secrets).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum BackendEvent {
    PeerDiscovered {
        device_id: String,
        display_name: String,
        os: String,
        address: String,
        port: u16,
    },
    PairingCodeReady {
        session_id: String,
        peer_name: String,
        sas_code: String,
        expires_in_secs: u64,
    },
    TransferProgress {
        transfer_id: String,
        state: String,
        unique_durable_bytes: u64,
        total_bytes: u64,
        speed_mib_per_sec: f64,
        eta_seconds: f64,
    },
    PathStatusChanged {
        transfer_id: String,
        path_id: String,
        status: String,
        goodput_mib_per_sec: f64,
        idle_reason: Option<String>,
    },
    TransferFinished {
        transfer_id: String,
        state: String,
        verified_blake3: Option<String>,
        error: Option<String>,
    },
}

/// Request to validate a receiver destination before approving a transfer.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoragePreflightRequest {
    pub destination_dir: String,
    pub required_bytes: u64,
    pub safety_margin_bytes: u64,
}

/// Response summarizing destination eligibility and free capacity.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoragePreflightResponse {
    pub eligible: bool,
    pub available_bytes: u64,
    pub required_with_margin_bytes: u64,
    pub volume_key: Option<String>,
    pub reason: Option<String>,
}

/// Request to start or resume a transfer session.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartTransferRequest {
    pub transfer_id: Option<String>,
    pub peer_device_id: String,
    pub source_paths: Vec<String>,
    pub mode: TransferMode,
    pub allow_metered: bool,
    pub resume: bool,
}

/// Structured error returned across IPC without leaking secrets or stack traces.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiError {
    pub code: String,
    pub message: String,
    pub recoverable: bool,
}

impl From<&NexFuseError> for ApiError {
    fn from(err: &NexFuseError) -> Self {
        let (code, recoverable) = match err {
            NexFuseError::InvalidPath(_) => ("INVALID_PATH", false),
            NexFuseError::InsufficientStorage { .. } => ("INSUFFICIENT_STORAGE", true),
            NexFuseError::IntegrityMismatch { .. } => ("INTEGRITY_MISMATCH", true),
            NexFuseError::Protocol(_) => ("PROTOCOL_ERROR", false),
            NexFuseError::Rejected(_) => ("REJECTED", false),
            NexFuseError::Tls(_) => ("TLS_ERROR", false),
            NexFuseError::Io(_) => ("IO_ERROR", true),
        };
        Self {
            code: code.to_string(),
            message: err.to_string(),
            recoverable,
        }
    }
}

/// Application settings persisted locally (zero mandatory cloud fields).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub device_display_name: String,
    pub listen_port: u16,
    pub default_mode: TransferMode,
    pub chunk_size_bytes: usize,
    pub global_buffer_budget_bytes: usize,
    pub visibility_mode: String,
    pub allow_metered_by_default: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            device_display_name: "NexFuse Device".into(),
            listen_port: crate::DEFAULT_PORT,
            default_mode: TransferMode::SmartAuto,
            chunk_size_bytes: crate::DEFAULT_CHUNK_SIZE,
            global_buffer_budget_bytes: crate::GLOBAL_PAYLOAD_BUFFER_BUDGET,
            visibility_mode: "everyone".into(),
            allow_metered_by_default: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn api_error_maps_recoverability_and_serializes() {
        let err = NexFuseError::InsufficientStorage {
            required: 100,
            available: 50,
        };
        let api = ApiError::from(&err);
        assert_eq!(api.code, "INSUFFICIENT_STORAGE");
        assert!(api.recoverable);
        let settings = AppSettings::default();
        assert!(!settings.allow_metered_by_default);
        assert_eq!(settings.listen_port, 45870);
    }
}
