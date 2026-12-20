//! NexFuse Tauri 2 desktop library entrypoint.

pub mod commands;
pub mod events;
pub mod services;
pub mod state;

use state::AppState;

/// Boots the Tauri 2 desktop runtime with least-privilege commands and managed state.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(AppState::new())
        .invoke_handler(tauri::generate_handler![
            commands::get_app_info,
            commands::get_platform_capabilities,
            commands::get_app_settings,
            commands::get_public_identity,
            commands::list_network_adapters,
            commands::get_wifi_snapshot,
            commands::trigger_wifi_scan,
            commands::get_network_preferences,
            commands::save_network_preferences,
            commands::evaluate_transfer_paths,
            commands::get_available_storage,
            commands::list_transfer_history,
            commands::get_active_transfer_status,
            commands::start_transfer,
            commands::pause_transfer,
            commands::resume_transfer,
            commands::cancel_transfer,
            commands::start_device_discovery,
            commands::start_device_pairing,
            commands::connect_wifi_network,
            commands::disconnect_wifi_network,
            commands::select_destination_folder,
            commands::run_storage_preflight,
        ])
        .run(tauri::generate_context!())
        .expect("error while running NexFuse desktop application");
}
