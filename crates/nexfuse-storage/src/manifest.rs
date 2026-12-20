//! Recursive folder traversal, disk-backed manifest indexing, conflicts, and small-file batching.

use crate::journal::TransferJournal;
use crate::validate_relative_path;
use nexfuse_core::{
    blake3_hex, chunk_count, NexFuseError, MAX_BATCH_PAYLOAD, SMALL_FILE_THRESHOLD,
};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::time::{Instant, UNIX_EPOCH};
use walkdir::WalkDir;

/// Conflict resolution policy for existing files at destination.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConflictPolicy {
    SkipIdentical,
    Rename,
    Replace,
}

/// Summary metrics emitted after scanning a directory tree into `TransferJournal`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ScanReport {
    pub files: u64,
    pub directories: u64,
    pub empty_directories: u64,
    pub zero_byte_files: u64,
    pub total_bytes: u64,
    pub skipped_symlinks: u64,
    pub inaccessible_entries: Vec<String>,
    pub elapsed_ms: u64,
}

/// One packed record inside a small-file batch (`<= 64 KiB` files, `<= 1 MiB` total batch).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SmallFileRecord {
    pub entry_id: i64,
    pub relative_path: String,
    pub blake3_hex: String,
    pub payload: Vec<u8>,
}

/// Bounded container packing multiple small files into one protocol payload (`<= 1 MiB`).
#[derive(Debug, Clone, Default)]
pub struct SmallFileBatch {
    pub records: Vec<SmallFileRecord>,
    pub payload_bytes: usize,
}

impl SmallFileBatch {
    /// Tries to append a small file (`<= 64 KiB`). Returns `false` if batch is full or file too large.
    pub fn try_push(&mut self, entry_id: i64, relative_path: String, data: Vec<u8>) -> bool {
        if data.len() > SMALL_FILE_THRESHOLD {
            return false;
        }
        if self.payload_bytes.saturating_add(data.len()) > MAX_BATCH_PAYLOAD {
            return false;
        }
        self.payload_bytes += data.len();
        self.records.push(SmallFileRecord {
            entry_id,
            relative_path,
            blake3_hex: blake3_hex(&data),
            payload: data,
        });
        true
    }
}

/// Streams a recursive directory scan directly into `journal` without holding the tree in RAM.
/// Skips symlinks/junctions to avoid loops and reports them honestly in `ScanReport`.
pub fn scan_tree_into_journal(
    root_dir: &Path,
    transfer_id: &str,
    chunk_size: usize,
    journal: &TransferJournal,
) -> Result<ScanReport, NexFuseError> {
    let start = Instant::now();
    let mut report = ScanReport::default();

    for item in WalkDir::new(root_dir).follow_links(false) {
        let entry = match item {
            Ok(e) => e,
            Err(e) => {
                report.inaccessible_entries.push(e.to_string());
                continue;
            }
        };
        let path = entry.path();
        if path == root_dir {
            continue;
        }
        let ft = entry.file_type();
        if ft.is_symlink() {
            report.skipped_symlinks += 1;
            continue;
        }
        let rel = match path.strip_prefix(root_dir) {
            Ok(r) => r.to_string_lossy().replace('\\', "/"),
            Err(_) => continue,
        };
        if let Err(e) = validate_relative_path(&rel) {
            report.inaccessible_entries.push(format!("{rel}: {e}"));
            continue;
        }

        if ft.is_dir() {
            let is_empty = std::fs::read_dir(path)
                .map(|mut rd| rd.next().is_none())
                .unwrap_or(false);
            if is_empty {
                report.empty_directories += 1;
            }
            report.directories += 1;
            let _ = journal.upsert_file(
                transfer_id,
                &rel,
                "directory",
                0,
                chunk_size,
                0,
                None,
                None,
            )?;
        } else if ft.is_file() {
            let meta = match entry.metadata() {
                Ok(m) => m,
                Err(e) => {
                    report.inaccessible_entries.push(format!("{rel}: {e}"));
                    continue;
                }
            };
            let size = meta.len();
            if size == 0 {
                report.zero_byte_files += 1;
            }
            let mtime_ms = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_millis() as i64);
            let chunks = chunk_count(size, chunk_size)?;
            let _ = journal.upsert_file(
                transfer_id,
                &rel,
                "file",
                size,
                chunk_size,
                chunks,
                None,
                mtime_ms,
            )?;
            report.files += 1;
            report.total_bytes = report.total_bytes.saturating_add(size);
        }
    }

    report.elapsed_ms = start.elapsed().as_millis() as u64;
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use nexfuse_core::DEFAULT_CHUNK_SIZE;
    use std::fs;
    use uuid::Uuid;

    #[test]
    fn scans_50_level_nested_tree_unicode_empty_dirs_and_zero_byte_files() {
        let root = std::env::temp_dir().join(format!("nexfuse_tree_{}", Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();

        // 50 nested directory levels
        let mut deep = root.clone();
        for i in 0..50 {
            deep = deep.join(format!("l{i}"));
        }
        fs::create_dir_all(&deep).unwrap();
        fs::write(deep.join("leaf.txt"), b"ok").unwrap();

        // Empty directory, zero-byte file, Unicode name, duplicate basenames in different dirs
        fs::create_dir_all(root.join("empty_dir")).unwrap();
        fs::write(root.join("zero.bin"), b"").unwrap();
        fs::write(root.join("café_日本語.txt"), b"unicode").unwrap();
        fs::create_dir_all(root.join("a")).unwrap();
        fs::create_dir_all(root.join("b")).unwrap();
        fs::write(root.join("a").join("same.txt"), b"1").unwrap();
        fs::write(root.join("b").join("same.txt"), b"2").unwrap();

        let j = TransferJournal::open_in_memory().unwrap();
        j.upsert_transfer("t-tree", "peer", "send", "Scanning", "mh", None, 1)
            .unwrap();
        let report = scan_tree_into_journal(&root, "t-tree", DEFAULT_CHUNK_SIZE, &j).unwrap();
        assert_eq!(report.files, 5);
        assert_eq!(report.empty_directories, 1);
        assert_eq!(report.zero_byte_files, 1);
        assert_eq!(report.directories, 53); // 50 nested + empty_dir + a + b

        // Bounded pagination works cleanly.
        let page1 = j.load_manifest_page("t-tree", 0, 10).unwrap();
        assert_eq!(page1.len(), 10);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn small_file_batch_enforces_64kib_and_1mib_bounds() {
        let mut batch = SmallFileBatch::default();
        assert!(!batch.try_push(1, "too_big.bin".into(), vec![0u8; SMALL_FILE_THRESHOLD + 1]));
        for i in 0..16 {
            assert!(batch.try_push(i, format!("f{i}.bin"), vec![1u8; SMALL_FILE_THRESHOLD]));
        }
        // 16 * 64 KiB == 1 MiB exactly -> 17th must be rejected.
        assert!(!batch.try_push(16, "overflow.bin".into(), vec![1u8; 1]));
        assert_eq!(batch.payload_bytes, MAX_BATCH_PAYLOAD);
    }
}
