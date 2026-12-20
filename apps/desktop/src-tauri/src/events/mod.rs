//! Bounded backend-to-frontend event definitions and throttled emitter helpers.

use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

/// Canonical IPC event channel name for NexFuse backend notifications.
pub const BACKEND_EVENT_CHANNEL: &str = "nexfuse://backend-event";

/// Typed events emitted from Rust to React. High-frequency progress events are throttled.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum DesktopEvent {
    NetworkAdapterConnected {
        stable_id: String,
        friendly_name: String,
    },
    NetworkAdapterDisconnected {
        stable_id: String,
        friendly_name: String,
    },
    DeviceDiscovered {
        device_id: String,
        display_name: String,
        os: String,
        address: String,
        port: u16,
    },
    DeviceUnavailable {
        device_id: String,
    },
    TransferStarted {
        transfer_id: String,
        total_bytes: u64,
    },
    TransferProgress {
        transfer_id: String,
        state: String,
        unique_durable_bytes: u64,
        total_bytes: u64,
        speed_mib_per_sec: f64,
        eta_seconds: f64,
    },
    PathThroughputUpdated {
        transfer_id: String,
        path_id: String,
        status: String,
        goodput_mib_per_sec: f64,
        idle_reason: Option<String>,
    },
    ChunkProgressUpdated {
        transfer_id: String,
        completed_chunks: u64,
        total_chunks: u64,
    },
    StorageWarning {
        destination_dir: String,
        available_bytes: u64,
        required_bytes: u64,
    },
    TransferPaused {
        transfer_id: String,
        reason: Option<String>,
    },
    TransferResumed {
        transfer_id: String,
    },
    TransferCompleted {
        transfer_id: String,
        verified_blake3: Option<String>,
    },
    TransferFailed {
        transfer_id: String,
        error_code: String,
        message: String,
    },
    RecoveryAvailable {
        transfer_id: String,
        state: String,
        completed_chunks: u64,
    },
}

/// Rate-limits high-frequency event emissions so the React UI thread is never flooded.
pub struct EventThrottler {
    min_interval: Duration,
    last_emit: Mutex<Option<Instant>>,
}

impl EventThrottler {
    pub fn new(min_interval: Duration) -> Self {
        Self {
            min_interval,
            last_emit: Mutex::new(None),
        }
    }

    pub fn emit_if_allowed(&self, app: &AppHandle, event: &DesktopEvent) -> bool {
        let mut guard = match self.last_emit.lock() {
            Ok(g) => g,
            Err(_) => return false,
        };
        let now = Instant::now();
        if let Some(prev) = *guard {
            if now.duration_since(prev) < self.min_interval {
                return false;
            }
        }
        *guard = Some(now);
        drop(guard);
        emit_event(app, event)
    }
}

/// Emits a single typed backend event to the frontend.
pub fn emit_event(app: &AppHandle, event: &DesktopEvent) -> bool {
    app.emit(BACKEND_EVENT_CHANNEL, event).is_ok()
}
