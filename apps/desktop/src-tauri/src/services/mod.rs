//! Service adapters bridging Tauri commands to existing NexFuse workspace crates.
//! Never leaks private keys, session tokens, or plaintext Wi-Fi passwords.

use nexfuse_core::contracts::ApiError;
use nexfuse_core::{
    TransferMode, DEFAULT_CHUNK_SIZE, DEFAULT_PORT, GLOBAL_PAYLOAD_BUFFER_BUDGET,
    INITIAL_IN_FLIGHT_PER_PATH, MAX_BATCH_PAYLOAD, PROTOCOL_VERSION, SMALL_FILE_THRESHOLD,
};
use nexfuse_network::selector::{select_paths, PathCandidate, PathDecision};
use nexfuse_platform::wifi::{
    list_wifi_interfaces, scan_wifi_networks, trigger_active_wlan_scan, WifiNetworkInfo,
};
use nexfuse_platform::{
    current_platform, enumerate_adapters, NetworkAdapterInfo, PlatformCapabilities,
};
use nexfuse_storage::available_space_bytes;
use nexfuse_storage::journal::TransferJournal;
use nexfuse_transfer::identity::DeviceIdentity;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Public application metadata returned to the frontend.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppInfoResponse {
    pub name: String,
    pub version: String,
    pub protocol_version: u16,
    pub default_port: u16,
    pub default_chunk_size_bytes: usize,
    pub small_file_threshold_bytes: usize,
    pub max_batch_payload_bytes: usize,
    pub initial_in_flight_per_path: usize,
    pub global_buffer_budget_bytes: usize,
    pub os_name: String,
    pub arch: String,
}

/// Public device identity summary (STRICTLY excludes private key bytes).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublicIdentityResponse {
    pub display_name: String,
    pub fingerprint_sha256: Option<String>,
    pub key_protected_at_rest: bool,
    pub identity_initialized: bool,
    pub status_note: String,
}

/// Available storage snapshot for a validated local path.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StorageInfoResponse {
    pub path: String,
    pub available_bytes: u64,
    pub available_gib: f64,
}

/// Summary row for a locally persisted transfer record.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransferSummaryItem {
    pub transfer_id: String,
    pub peer_id: String,
    pub direction: String,
    pub state: String,
    pub updated_at_ms: i64,
}

/// Read-only Wi-Fi interface + cached network scan snapshot.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WifiSnapshotResponse {
    pub interface_count: usize,
    pub interfaces: Vec<nexfuse_platform::wifi::WifiInterfaceInfo>,
    pub networks: Vec<WifiNetworkInfo>,
    pub scan_note: Option<String>,
}

/// Honest structured response for deferred or unavailable commands.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommandUnavailableResponse {
    pub command: String,
    pub status: String,
    pub reason: String,
}

pub fn get_app_info() -> AppInfoResponse {
    AppInfoResponse {
        name: "NexFuse".into(),
        version: env!("CARGO_PKG_VERSION").into(),
        protocol_version: PROTOCOL_VERSION,
        default_port: DEFAULT_PORT,
        default_chunk_size_bytes: DEFAULT_CHUNK_SIZE,
        small_file_threshold_bytes: SMALL_FILE_THRESHOLD,
        max_batch_payload_bytes: MAX_BATCH_PAYLOAD,
        initial_in_flight_per_path: INITIAL_IN_FLIGHT_PER_PATH,
        global_buffer_budget_bytes: GLOBAL_PAYLOAD_BUFFER_BUDGET,
        os_name: std::env::consts::OS.into(),
        arch: std::env::consts::ARCH.into(),
    }
}

pub fn get_platform_capabilities() -> PlatformCapabilities {
    current_platform()
}

pub fn get_network_adapters() -> Result<Vec<NetworkAdapterInfo>, ApiError> {
    enumerate_adapters().map_err(|e| ApiError::from(&e))
}

pub fn get_public_identity(identity_dir: &Path, display_name: &str) -> PublicIdentityResponse {
    let cert_path = identity_dir.join("device_cert.der");
    if !cert_path.exists() {
        return PublicIdentityResponse {
            display_name: display_name.to_string(),
            fingerprint_sha256: None,
            key_protected_at_rest: cfg!(target_os = "windows"),
            identity_initialized: false,
            status_note:
                "No local desktop identity created yet. Read-only check did not generate keys."
                    .into(),
        };
    }

    match DeviceIdentity::load_or_create(identity_dir, vec!["localhost".into()]) {
        Ok(id) => PublicIdentityResponse {
            display_name: display_name.to_string(),
            fingerprint_sha256: Some(id.fingerprint_sha256),
            key_protected_at_rest: id.key_protected_at_rest,
            identity_initialized: true,
            status_note: if id.key_protected_at_rest {
                "Device key protected at rest with Windows DPAPI (current-user scope).".into()
            } else {
                "Device identity loaded (platform key protection unavailable).".into()
            },
        },
        Err(err) => PublicIdentityResponse {
            display_name: display_name.to_string(),
            fingerprint_sha256: None,
            key_protected_at_rest: cfg!(target_os = "windows"),
            identity_initialized: false,
            status_note: format!("Identity load failed safely: {err}"),
        },
    }
}

pub fn get_available_storage(target_path: &Path) -> Result<StorageInfoResponse, ApiError> {
    let available_bytes = available_space_bytes(target_path).map_err(|e| ApiError::from(&e))?;
    Ok(StorageInfoResponse {
        path: target_path.display().to_string(),
        available_bytes,
        available_gib: available_bytes as f64 / (1024.0 * 1024.0 * 1024.0),
    })
}

pub fn list_local_transfers(journal_path: &Path) -> Result<Vec<TransferSummaryItem>, ApiError> {
    if !journal_path.exists() {
        return Ok(Vec::new());
    }
    let journal = TransferJournal::open(journal_path).map_err(|e| ApiError::from(&e))?;
    let rows = journal
        .list_transfers(None)
        .map_err(|e| ApiError::from(&e))?;
    Ok(rows
        .into_iter()
        .map(
            |(transfer_id, peer_id, direction, state, updated_at_ms)| TransferSummaryItem {
                transfer_id,
                peer_id,
                direction,
                state,
                updated_at_ms,
            },
        )
        .collect())
}

pub fn get_wifi_snapshot() -> WifiSnapshotResponse {
    let interfaces = match list_wifi_interfaces() {
        Ok(list) => list,
        Err(err) => {
            return WifiSnapshotResponse {
                interface_count: 0,
                interfaces: Vec::new(),
                networks: Vec::new(),
                scan_note: Some(format!("Wi-Fi interface enumeration unavailable: {err}")),
            };
        }
    };

    let interface_count = interfaces.len();
    match scan_wifi_networks() {
        Ok(networks) => WifiSnapshotResponse {
            interface_count,
            interfaces,
            networks,
            scan_note: None,
        },
        Err(err) => WifiSnapshotResponse {
            interface_count,
            interfaces,
            networks: Vec::new(),
            scan_note: Some(format!(
                "Wi-Fi network list unavailable (OS permission or adapter state): {err}"
            )),
        },
    }
}

pub fn trigger_wifi_scan() -> WifiSnapshotResponse {
    #[cfg(target_os = "windows")]
    let active_err = trigger_active_wlan_scan().err().map(|e| e.to_string());
    #[cfg(not(target_os = "windows"))]
    let active_err: Option<String> = None;

    let mut snap = get_wifi_snapshot();
    if snap.scan_note.is_none() {
        snap.scan_note = active_err;
    }
    snap
}

/// Evaluates current local adapters through the real Rust `nexfuse_network::selector::select_paths`.
/// Never duplicates path-selection or metered consent rules inside the frontend.
pub fn evaluate_paths(
    mode: TransferMode,
    disabled_ids: &[String],
    manual_ids: &[String],
    consented_metered_ids: &[String],
) -> Result<Vec<PathDecision>, ApiError> {
    let adapters = enumerate_adapters().map_err(|e| ApiError::from(&e))?;
    let candidates: Vec<PathCandidate> = adapters
        .into_iter()
        .filter(|a| !disabled_ids.contains(&a.stable_id))
        .map(|adapter| {
            let allow_metered = consented_metered_ids.contains(&adapter.stable_id);
            let user_selected = manual_ids.contains(&adapter.stable_id);
            PathCandidate {
                reachable: false, // Peer reachability is only true after authenticated probe
                rtt_ms: 0.0,
                measured_bps: 0.0,
                stability: 1.0,
                allow_metered,
                user_selected,
                adapter,
            }
        })
        .collect();
    Ok(select_paths(mode, &candidates))
}

pub fn unavailable_error(command: &str, reason: &str) -> ApiError {
    ApiError {
        code: "UNAVAILABLE".into(),
        message: format!("{command} is not yet wired to the desktop UI: {reason}"),
        recoverable: true,
    }
}
