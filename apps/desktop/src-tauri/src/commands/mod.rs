//! Typed Tauri IPC command handlers.
//! Read-only commands call directly into shared NexFuse backend crates;
//! deferred mutating commands return honest structured `UNAVAILABLE` errors.

use crate::services::{
    self, AppInfoResponse, PublicIdentityResponse, StorageInfoResponse, TransferSummaryItem,
    WifiSnapshotResponse,
};
use crate::state::AppState;
use nexfuse_core::contracts::{
    ApiError, AppSettings, StartTransferRequest, StoragePreflightRequest, StoragePreflightResponse,
};
use nexfuse_platform::{NetworkAdapterInfo, PlatformCapabilities};
use std::path::PathBuf;
use tauri::State;

#[tauri::command]
pub fn get_app_info() -> AppInfoResponse {
    services::get_app_info()
}

#[tauri::command]
pub fn get_platform_capabilities() -> PlatformCapabilities {
    services::get_platform_capabilities()
}

#[tauri::command]
pub fn get_app_settings(state: State<'_, AppState>) -> Result<AppSettings, ApiError> {
    state
        .settings
        .lock()
        .map(|s| s.clone())
        .map_err(|_| ApiError {
            code: "STATE_LOCK_ERROR".into(),
            message: "Unable to read application settings".into(),
            recoverable: true,
        })
}

#[tauri::command]
pub fn get_public_identity(state: State<'_, AppState>) -> Result<PublicIdentityResponse, ApiError> {
    let display_name = state
        .settings
        .lock()
        .map(|s| s.device_display_name.clone())
        .unwrap_or_else(|_| "NexFuse Device".into());
    Ok(services::get_public_identity(
        &state.identity_dir,
        &display_name,
    ))
}

#[tauri::command]
pub fn list_network_adapters() -> Result<Vec<NetworkAdapterInfo>, ApiError> {
    services::get_network_adapters()
}

#[tauri::command]
pub fn get_wifi_snapshot() -> WifiSnapshotResponse {
    services::get_wifi_snapshot()
}

#[tauri::command]
pub fn get_available_storage(path: Option<String>) -> Result<StorageInfoResponse, ApiError> {
    let target = match path {
        Some(raw) if !raw.trim().is_empty() => {
            if raw.contains('\0') {
                return Err(ApiError {
                    code: "INVALID_PATH".into(),
                    message: "Path must not contain NUL bytes".into(),
                    recoverable: false,
                });
            }
            PathBuf::from(raw.trim())
        }
        _ => std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")),
    };
    if !target.exists() {
        return Err(ApiError {
            code: "INVALID_PATH".into(),
            message: "Target path does not exist".into(),
            recoverable: false,
        });
    }
    services::get_available_storage(&target)
}

#[tauri::command]
pub fn list_transfer_history(
    state: State<'_, AppState>,
) -> Result<Vec<TransferSummaryItem>, ApiError> {
    services::list_local_transfers(&state.journal_path)
}

#[tauri::command]
pub fn get_active_transfer_status(
    state: State<'_, AppState>,
) -> Result<Vec<TransferSummaryItem>, ApiError> {
    let all = services::list_local_transfers(&state.journal_path)?;
    Ok(all
        .into_iter()
        .filter(|t| {
            matches!(
                t.state.as_str(),
                "Created"
                    | "Scanning"
                    | "ManifestReady"
                    | "AwaitingApproval"
                    | "Transferring"
                    | "Paused"
                    | "Interrupted"
                    | "Recovering"
                    | "Verifying"
            )
        })
        .collect())
}

// --- Prepared interfaces for Phase 6.2+ (honest structured UNAVAILABLE responses) ---

#[tauri::command]
pub fn start_transfer(_request: StartTransferRequest) -> Result<String, ApiError> {
    Err(services::unavailable_error(
        "start_transfer",
        "Interactive transfer initiation is scheduled for Phase 6.2.",
    ))
}

#[tauri::command]
pub fn pause_transfer(_transfer_id: String) -> Result<(), ApiError> {
    Err(services::unavailable_error(
        "pause_transfer",
        "Live GUI pause controls are scheduled for Phase 6.2.",
    ))
}

#[tauri::command]
pub fn resume_transfer(_transfer_id: String) -> Result<(), ApiError> {
    Err(services::unavailable_error(
        "resume_transfer",
        "Live GUI resume controls are scheduled for Phase 6.2.",
    ))
}

#[tauri::command]
pub fn cancel_transfer(_transfer_id: String) -> Result<(), ApiError> {
    Err(services::unavailable_error(
        "cancel_transfer",
        "Live GUI cancel controls are scheduled for Phase 6.2.",
    ))
}

#[tauri::command]
pub fn start_device_discovery() -> Result<(), ApiError> {
    Err(services::unavailable_error(
        "start_device_discovery",
        "GUI discovery session controls are scheduled for Phase 6.2.",
    ))
}

#[tauri::command]
pub fn start_device_pairing(_device_id: String) -> Result<String, ApiError> {
    Err(services::unavailable_error(
        "start_device_pairing",
        "GUI SAS pairing workflow is scheduled after pairing commit-reveal hardening.",
    ))
}

#[tauri::command]
pub fn connect_wifi_network(_interface_description: String, _ssid: String) -> Result<(), ApiError> {
    Err(services::unavailable_error(
        "connect_wifi_network",
        "Native Wi-Fi connect/disconnect requires the Phase 6.2 explicit consent dialog.",
    ))
}

#[tauri::command]
pub fn select_destination_folder() -> Result<String, ApiError> {
    Err(services::unavailable_error(
        "select_destination_folder",
        "Native OS folder picker dialog integration is scheduled for Phase 6.2.",
    ))
}

#[tauri::command]
pub fn run_storage_preflight(
    _request: StoragePreflightRequest,
) -> Result<StoragePreflightResponse, ApiError> {
    Err(services::unavailable_error(
        "run_storage_preflight",
        "Interactive receiver storage preflight workflow is scheduled for Phase 6.2.",
    ))
}
