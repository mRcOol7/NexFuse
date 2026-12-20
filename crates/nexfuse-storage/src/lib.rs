//! Storage preflight, safe relative-path validation, staging files, and `rusqlite` journal.

use nexfuse_core::NexFuseError;
use std::path::{Component, Path};

const WINDOWS_RESERVED_NAMES: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// Validates that a peer-supplied relative path cannot escape the receiver destination root.
pub fn validate_relative_path(raw: &str) -> Result<(), NexFuseError> {
    if raw.is_empty() || raw.contains('\0') {
        return Err(NexFuseError::InvalidPath("empty or contains NUL".into()));
    }
    if raw.contains(':') {
        return Err(NexFuseError::InvalidPath(
            "drive prefix or alternate data stream not allowed".into(),
        ));
    }
    let path = Path::new(raw);
    if path.is_absolute() {
        return Err(NexFuseError::InvalidPath(
            "absolute path not allowed".into(),
        ));
    }
    for component in path.components() {
        match component {
            Component::Normal(os_name) => {
                let name = os_name.to_string_lossy();
                if name.ends_with(' ') || name.ends_with('.') {
                    return Err(NexFuseError::InvalidPath(format!(
                        "trailing dot/space not allowed: {name}"
                    )));
                }
                let stem = name.split('.').next().unwrap_or(&name).to_ascii_uppercase();
                if WINDOWS_RESERVED_NAMES.contains(&stem.as_str()) {
                    return Err(NexFuseError::InvalidPath(format!(
                        "reserved Windows name not allowed: {name}"
                    )));
                }
            }
            _ => {
                return Err(NexFuseError::InvalidPath(format!(
                    "disallowed path component in: {raw}"
                )));
            }
        }
    }
    Ok(())
}

/// Validates available bytes against required bytes + safety margin using checked arithmetic.
pub fn check_capacity(
    required: u64,
    safety_margin: u64,
    available: u64,
) -> Result<(), NexFuseError> {
    let total_needed = required
        .checked_add(safety_margin)
        .ok_or_else(|| NexFuseError::Protocol("capacity calculation overflow".into()))?;
    if available < total_needed {
        return Err(NexFuseError::InsufficientStorage {
            required: total_needed,
            available,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_unsafe_relative_paths() {
        assert!(validate_relative_path("../escape.bin").is_err());
        assert!(validate_relative_path("C:\\Windows\\system32").is_err());
        assert!(validate_relative_path("file.txt:ads").is_err());
        assert!(validate_relative_path("CON.txt").is_err());
        assert!(validate_relative_path("bad. ").is_err());
        assert!(validate_relative_path("folder/sub/file.bin").is_ok());
    }

    #[test]
    fn capacity_check_enforces_margin() {
        assert!(check_capacity(100, 20, 120).is_ok());
        assert!(check_capacity(100, 20, 119).is_err());
        assert!(check_capacity(u64::MAX, 1, u64::MAX).is_err());
    }
}
