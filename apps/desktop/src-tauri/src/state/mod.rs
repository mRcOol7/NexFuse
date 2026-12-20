//! Typed IPC state shared across Tauri commands (zero private keys, passwords, or secrets).

use nexfuse_core::contracts::AppSettings;
use nexfuse_core::TransferMode;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Non-secret user preferences for NexFuse transfer path selection.
/// Persisted locally using stable adapter IDs — never stores Wi-Fi credentials.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkPreferences {
    pub transfer_mode: TransferMode,
    /// Adapters disabled by the user for NexFuse transfers (OS adapters stay enabled).
    pub disabled_adapter_ids: Vec<String>,
    /// Adapters explicitly selected in `Manual` mode.
    pub manual_selected_adapter_ids: Vec<String>,
    /// Metered or unknown-cost adapters explicitly approved by the user.
    pub consented_metered_adapter_ids: Vec<String>,
}

impl Default for NetworkPreferences {
    fn default() -> Self {
        Self {
            transfer_mode: TransferMode::SmartAuto,
            disabled_adapter_ids: Vec::new(),
            manual_selected_adapter_ids: Vec::new(),
            consented_metered_adapter_ids: Vec::new(),
        }
    }
}

impl NetworkPreferences {
    pub fn load_from(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|raw| serde_json::from_str::<Self>(&raw).ok())
            .unwrap_or_default()
    }

    pub fn save_to(&self, path: &Path) -> Result<(), std::io::Error> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, json)?;
        std::fs::rename(tmp, path)?;
        Ok(())
    }
}

/// Application state managed by Tauri.
pub struct AppState {
    pub settings: Mutex<AppSettings>,
    pub network_prefs: Mutex<NetworkPreferences>,
    pub network_prefs_path: PathBuf,
    pub identity_dir: PathBuf,
    pub journal_path: PathBuf,
}

impl AppState {
    pub fn new() -> Self {
        let base_dir = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir)
            .join("NexFuse");
        let network_prefs_path = base_dir.join("network_prefs.json");
        let network_prefs = NetworkPreferences::load_from(&network_prefs_path);
        Self {
            settings: Mutex::new(AppSettings::default()),
            network_prefs: Mutex::new(network_prefs),
            network_prefs_path,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn network_preferences_roundtrip_atomically() {
        let dir = std::env::temp_dir().join(format!("nexfuse_prefs_{}", std::process::id()));
        let path = dir.join("network_prefs.json");
        let prefs = NetworkPreferences {
            transfer_mode: TransferMode::Failover,
            disabled_adapter_ids: vec!["adapter-disabled".into()],
            manual_selected_adapter_ids: vec!["adapter-eth".into()],
            consented_metered_adapter_ids: vec![],
        };
        prefs.save_to(&path).unwrap();
        let loaded = NetworkPreferences::load_from(&path);
        assert_eq!(loaded.transfer_mode, TransferMode::Failover);
        assert_eq!(loaded.disabled_adapter_ids, vec!["adapter-disabled"]);
        let _ = std::fs::remove_dir_all(dir);
    }
}
