//! Volume identity helpers (uses official Windows `GetVolumeInformationW`).
//! Distinguishes physical drives even if Windows reassigns the same drive letter.

use nexfuse_core::NexFuseError;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Persistent identity metadata for a destination storage volume.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VolumeIdentity {
    pub root_path: String,
    pub serial_number: u32,
    pub filesystem_name: String,
    pub label: String,
}

impl VolumeIdentity {
    /// Returns a compact stable identifier string suitable for `recovery_metadata.volume_label`.
    pub fn stable_key(&self) -> String {
        format!(
            "{}:{:08X}:{}",
            self.root_path, self.serial_number, self.filesystem_name
        )
    }
}

/// Queries the real volume serial number, label, and filesystem on Windows.
#[cfg(target_os = "windows")]
#[allow(unsafe_code)]
pub fn query_volume_identity(path: &Path) -> Result<VolumeIdentity, NexFuseError> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::GetVolumeInformationW;

    let canonical = std::fs::canonicalize(path)?;
    let canon_s = canonical.to_string_lossy();
    let trimmed = canon_s.strip_prefix(r"\\?\").unwrap_or(&canon_s);
    let root = if trimmed.len() >= 3 && trimmed.as_bytes()[1] == b':' {
        format!(r"{}\", &trimmed[..2])
    } else {
        trimmed.to_string()
    };

    let root_wide: Vec<u16> = std::ffi::OsStr::new(&root)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let mut vol_name = [0u16; 261];
    let mut fs_name = [0u16; 261];
    let mut serial = 0u32;
    let mut max_comp = 0u32;
    let mut flags = 0u32;

    let ok = unsafe {
        GetVolumeInformationW(
            root_wide.as_ptr(),
            vol_name.as_mut_ptr(),
            vol_name.len() as u32,
            &mut serial,
            &mut max_comp,
            &mut flags,
            fs_name.as_mut_ptr(),
            fs_name.len() as u32,
        )
    };
    if ok == 0 {
        return Err(NexFuseError::Io(std::io::Error::last_os_error()));
    }
    let label_end = vol_name
        .iter()
        .position(|&c| c == 0)
        .unwrap_or(vol_name.len());
    let fs_end = fs_name
        .iter()
        .position(|&c| c == 0)
        .unwrap_or(fs_name.len());
    Ok(VolumeIdentity {
        root_path: root,
        serial_number: serial,
        filesystem_name: String::from_utf16_lossy(&fs_name[..fs_end]),
        label: String::from_utf16_lossy(&vol_name[..label_end]),
    })
}

#[cfg(not(target_os = "windows"))]
pub fn query_volume_identity(path: &Path) -> Result<VolumeIdentity, NexFuseError> {
    Ok(VolumeIdentity {
        root_path: path.to_string_lossy().to_string(),
        serial_number: 0,
        filesystem_name: "unknown".into(),
        label: String::new(),
    })
}

/// Verifies a previously recorded volume key matches the currently mounted volume.
/// Rejects swapped external drives sharing the same drive letter.
pub fn verify_volume_matches(
    expected_key: &str,
    current: &VolumeIdentity,
) -> Result<(), NexFuseError> {
    let actual = current.stable_key();
    if expected_key != actual {
        return Err(NexFuseError::Rejected(format!(
            "destination volume changed: expected {expected_key}, found {actual} (explicit re-approval required)"
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn volume_identity_detects_swapped_drive_on_same_letter() {
        let vol = query_volume_identity(Path::new(".")).unwrap();
        let key = vol.stable_key();
        verify_volume_matches(&key, &vol).unwrap();
        let swapped = VolumeIdentity {
            serial_number: vol.serial_number.wrapping_add(1),
            ..vol
        };
        assert!(verify_volume_matches(&key, &swapped).is_err());
    }
}
