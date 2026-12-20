//! Typed IPC state shared across Tauri commands (zero private keys or session secrets).

use nexfuse_core::contracts::AppSettings;
use std::path::PathBuf;
use std::sync::Mutex;

/// Application state managed by Tauri.
pub struct AppState {
    pub settings: Mutex<AppSettings>,
    pub identity_dir: PathBuf,
    pub journal_path: PathBuf,
}

impl AppState {
    pub fn new() -> Self {
        let base_dir = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir)
            .join("NexFuse");
        Self {
            settings: Mutex::new(AppSettings::default()),
            identity_dir: base_dir.join("identity"),
            journal_path: base_dir.join("nexfuse_transfers.db"),
        }
    }
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}
