//! Storage preflight, safe relative-path validation, streaming BLAKE3, atomic staging,
//! durable `rusqlite` recovery journal, and recursive directory manifests.

pub mod journal;
pub mod manifest;
pub mod volume;

use nexfuse_core::{NexFuseError, DEFAULT_CHUNK_SIZE};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Component, Path, PathBuf};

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

/// Ensures the receiver destination path exists and is a writable directory.
pub fn ensure_destination_dir(dest: &Path) -> Result<PathBuf, NexFuseError> {
    if dest.as_os_str().is_empty() {
        return Err(NexFuseError::InvalidPath(
            "destination directory cannot be empty".into(),
        ));
    }
    if dest.exists() {
        if !dest.is_dir() {
            return Err(NexFuseError::InvalidPath(format!(
                "destination is not a directory: {}",
                dest.display()
            )));
        }
    } else {
        fs::create_dir_all(dest)?;
    }
    let canonical = fs::canonicalize(dest)?;
    Ok(canonical)
}

/// Returns caller-available free bytes on the volume hosting `dir`.
pub fn available_space_bytes(dir: &Path) -> Result<u64, NexFuseError> {
    let bytes = fs2::available_space(dir)?;
    Ok(bytes)
}

/// Computes the BLAKE3 hex digest of a file using a single bounded streaming buffer.
pub fn hash_file_streaming(path: &Path) -> Result<(u64, String), NexFuseError> {
    let mut file = File::open(path)?;
    let mut hasher = blake3::Hasher::new();
    let mut buf = vec![0u8; DEFAULT_CHUNK_SIZE.min(1024 * 1024)];
    let mut total: u64 = 0;
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        total = total
            .checked_add(n as u64)
            .ok_or_else(|| NexFuseError::Protocol("file size overflow".into()))?;
    }
    Ok((total, hasher.finalize().to_hex().to_string()))
}

/// App-owned staging file written inside the approved destination directory.
/// Automatically removes only its own `.nexfuse.part` file if dropped before publishing.
pub struct StagingFile {
    file: Option<File>,
    part_path: PathBuf,
    final_path: PathBuf,
    expected_size: u64,
    published: bool,
    keep_on_drop: bool,
}

impl StagingFile {
    /// Creates a new staging file inside `dest_dir` for a validated single filename.
    pub fn create(
        dest_dir: &Path,
        file_name: &str,
        transfer_id: &str,
        expected_size: u64,
        overwrite: bool,
    ) -> Result<Self, NexFuseError> {
        validate_relative_path(file_name)?;
        if file_name.contains('/') || file_name.contains('\\') {
            return Err(NexFuseError::InvalidPath(
                "single-file Phase 1 expects a plain file name".into(),
            ));
        }
        let final_path = dest_dir.join(file_name);
        if final_path.exists() && !overwrite {
            return Err(NexFuseError::Rejected(format!(
                "destination file already exists (overwrite not approved): {}",
                final_path.display()
            )));
        }
        let part_name = format!("{file_name}.{transfer_id}.nexfuse.part");
        let part_path = dest_dir.join(part_name);
        let file = OpenOptions::new()
            .create_new(true)
            .read(true)
            .write(true)
            .open(&part_path)?;
        Ok(Self {
            file: Some(file),
            part_path,
            final_path,
            expected_size,
            published: false,
            keep_on_drop: false,
        })
    }

    /// Opens an existing staging file for resume (or creates it if absent).
    pub fn open_for_resume(
        dest_dir: &Path,
        file_name: &str,
        transfer_id: &str,
        expected_size: u64,
        overwrite: bool,
    ) -> Result<(Self, bool), NexFuseError> {
        validate_relative_path(file_name)?;
        let final_path = dest_dir.join(file_name);
        if final_path.exists() && !overwrite {
            return Err(NexFuseError::Rejected(format!(
                "destination file already exists (overwrite not approved): {}",
                final_path.display()
            )));
        }
        let part_path = dest_dir.join(format!("{file_name}.{transfer_id}.nexfuse.part"));
        let existed = part_path.exists();
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(&part_path)?;
        Ok((
            Self {
                file: Some(file),
                part_path,
                final_path,
                expected_size,
                published: false,
                keep_on_drop: true,
            },
            existed,
        ))
    }

    /// Flushes data durably to disk (`sync_data()`) without closing the staging file.
    pub fn sync_data(&self) -> Result<(), NexFuseError> {
        let file = self
            .file
            .as_ref()
            .ok_or_else(|| NexFuseError::Protocol("staging file already closed".into()))?;
        file.sync_data()?;
        Ok(())
    }

    /// Marks the staging file to remain on disk if dropped (used for future persistent resume).
    /// Do NOT call this after integrity mismatch or explicit rejection.
    pub fn preserve_for_resume(&mut self) {
        self.keep_on_drop = true;
    }

    /// Discards any `preserve_for_resume` flag so cleanup runs on drop (e.g., on corruption).
    pub fn discard_on_drop(&mut self) {
        self.keep_on_drop = false;
    }

    /// Writes a verified chunk payload at a validated byte offset.
    pub fn write_chunk_at(&mut self, offset: u64, data: &[u8]) -> Result<(), NexFuseError> {
        let end = offset
            .checked_add(data.len() as u64)
            .ok_or_else(|| NexFuseError::Protocol("chunk offset overflow".into()))?;
        if end > self.expected_size {
            return Err(NexFuseError::Protocol(format!(
                "chunk range {offset}..{end} exceeds expected size {}",
                self.expected_size
            )));
        }
        let file = self
            .file
            .as_mut()
            .ok_or_else(|| NexFuseError::Protocol("staging file already closed".into()))?;
        file.seek(SeekFrom::Start(offset))?;
        file.write_all(data)?;
        Ok(())
    }

    /// Flushes data, verifies whole-file length and BLAKE3 digest, and atomically publishes.
    pub fn verify_and_publish(
        mut self,
        expected_blake3: &str,
    ) -> Result<(u64, PathBuf), NexFuseError> {
        let file = self
            .file
            .take()
            .ok_or_else(|| NexFuseError::Protocol("staging file already closed".into()))?;
        file.sync_data()?;
        drop(file);

        let (actual_size, actual_hash) = hash_file_streaming(&self.part_path)?;
        if actual_size != self.expected_size {
            return Err(NexFuseError::Protocol(format!(
                "size mismatch: expected {}, got {actual_size}",
                self.expected_size
            )));
        }
        if actual_hash != expected_blake3 {
            return Err(NexFuseError::IntegrityMismatch {
                expected: expected_blake3.to_string(),
                actual: actual_hash,
            });
        }

        if self.final_path.exists() {
            fs::remove_file(&self.final_path)?;
        }
        fs::rename(&self.part_path, &self.final_path)?;
        self.published = true;
        Ok((actual_size, self.final_path.clone()))
    }

    /// Path of the app-owned staging file.
    pub fn part_path(&self) -> &Path {
        &self.part_path
    }
}

impl Drop for StagingFile {
    fn drop(&mut self) {
        if !self.published && !self.keep_on_drop {
            let _ = self.file.take();
            let _ = fs::remove_file(&self.part_path);
        }
    }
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

    #[test]
    fn staging_cleans_up_on_integrity_mismatch() {
        let dir = std::env::temp_dir().join(format!("nexfuse_stg_test_{}", std::process::id()));
        let dest = ensure_destination_dir(&dir).unwrap();
        let mut stg = StagingFile::create(&dest, "sample.bin", "tx1", 5, true).unwrap();
        let part = stg.part_path().to_path_buf();
        stg.write_chunk_at(0, b"hello").unwrap();
        assert!(part.exists());
        let res = stg.verify_and_publish("deadbeef");
        assert!(matches!(res, Err(NexFuseError::IntegrityMismatch { .. })));
        assert!(!part.exists());
        assert!(!dest.join("sample.bin").exists());
        let _ = fs::remove_dir_all(&dest);
    }
}
