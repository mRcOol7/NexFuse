//! Durable SQLite (`rusqlite`) transfer recovery journal.
//!
//! Persistence invariant (enforced by callers):
//! 1. Validate incoming chunk BLAKE3.
//! 2. Write payload at checked offset in staging file.
//! 3. Flush staging file durably (`sync_data()`).
//! 4. Commit durable receipt(s) via `commit_durable_chunk_batch`.
//! 5. Send durable ACK to sender.

use nexfuse_core::NexFuseError;
use rusqlite::{params, Connection, OptionalExtension};
use std::collections::HashSet;
use std::path::Path;

const CURRENT_SCHEMA_VERSION: u32 = 2;

/// Complete NexFuse transfer lifecycle state machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransferLifecycleState {
    Created,
    Scanning,
    ManifestReady,
    AwaitingApproval,
    Transferring,
    Paused,
    Interrupted,
    Recovering,
    Verifying,
    Completed,
    PartiallyCompleted,
    Failed,
    Cancelled,
}

impl TransferLifecycleState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Created => "Created",
            Self::Scanning => "Scanning",
            Self::ManifestReady => "ManifestReady",
            Self::AwaitingApproval => "AwaitingApproval",
            Self::Transferring => "Transferring",
            Self::Paused => "Paused",
            Self::Interrupted => "Interrupted",
            Self::Recovering => "Recovering",
            Self::Verifying => "Verifying",
            Self::Completed => "Completed",
            Self::PartiallyCompleted => "PartiallyCompleted",
            Self::Failed => "Failed",
            Self::Cancelled => "Cancelled",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "Created" => Some(Self::Created),
            "Scanning" => Some(Self::Scanning),
            "ManifestReady" => Some(Self::ManifestReady),
            "AwaitingApproval" => Some(Self::AwaitingApproval),
            "Transferring" => Some(Self::Transferring),
            "Paused" => Some(Self::Paused),
            "Interrupted" => Some(Self::Interrupted),
            "Recovering" => Some(Self::Recovering),
            "Verifying" => Some(Self::Verifying),
            "Completed" => Some(Self::Completed),
            "PartiallyCompleted" => Some(Self::PartiallyCompleted),
            "Failed" => Some(Self::Failed),
            "Cancelled" => Some(Self::Cancelled),
            _ => None,
        }
    }

    /// Enforces legal lifecycle transitions.
    pub fn can_transition_to(self, next: Self) -> bool {
        use TransferLifecycleState::*;
        if self == next {
            return true;
        }
        matches!(
            (self, next),
            (Created, Scanning | AwaitingApproval | Cancelled | Failed)
                | (Scanning, ManifestReady | Failed | Cancelled)
                | (ManifestReady, AwaitingApproval | Failed | Cancelled)
                | (AwaitingApproval, Transferring | Cancelled | Failed)
                | (
                    Transferring,
                    Paused | Interrupted | Recovering | Verifying | Failed | Cancelled
                )
                | (Paused, Transferring | Recovering | Cancelled)
                | (Interrupted, Recovering | Paused | Failed | Cancelled)
                | (Recovering, Transferring | Paused | Failed | Cancelled)
                | (Verifying, Completed | PartiallyCompleted | Failed)
        )
    }
}

/// Lightweight transfer row returned by `list_transfers`.
pub type TransferListRow = (String, String, String, String, i64);

/// Durable transfer journal backed by SQLite in WAL mode with `synchronous = FULL`.
pub struct TransferJournal {
    conn: Connection,
}

/// Summary row for a single file entry stored inside `transfer_files`.
#[derive(Debug, Clone)]
pub struct JournalFileRow {
    pub entry_id: i64,
    pub transfer_id: String,
    pub relative_path: String,
    pub entry_type: String,
    pub size_bytes: u64,
    pub chunk_size: usize,
    pub chunk_count: u64,
    pub expected_blake3: Option<String>,
    pub source_mtime_ms: Option<i64>,
}

/// Result of reconciling durable SQLite receipts against an on-disk staging file after restart.
#[derive(Debug, Clone)]
pub struct ReconciliationReport {
    pub entry_id: i64,
    pub durable_chunks: HashSet<u64>,
    pub missing_chunks: Vec<u64>,
    pub staging_exists: bool,
    pub staging_size_bytes: u64,
}

fn db_err(e: rusqlite::Error) -> NexFuseError {
    NexFuseError::Protocol(format!("sqlite error: {e}"))
}

impl TransferJournal {
    /// Opens (or creates) a SQLite journal database and runs forward-only schema migrations.
    pub fn open(path: &Path) -> Result<Self, NexFuseError> {
        let conn = Connection::open(path).map_err(db_err)?;
        Self::init(conn)
    }

    /// Opens an in-memory SQLite journal (useful for unit tests).
    pub fn open_in_memory() -> Result<Self, NexFuseError> {
        let conn = Connection::open_in_memory().map_err(db_err)?;
        Self::init(conn)
    }

    fn init(conn: Connection) -> Result<Self, NexFuseError> {
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = FULL;
             PRAGMA foreign_keys = ON;
             PRAGMA busy_timeout = 5000;",
        )
        .map_err(db_err)?;
        let journal = Self { conn };
        journal.migrate()?;
        Ok(journal)
    }

    fn migrate(&self) -> Result<(), NexFuseError> {
        let version: u32 = self
            .conn
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .map_err(db_err)?;
        if version > CURRENT_SCHEMA_VERSION {
            return Err(NexFuseError::Protocol(format!(
                "unsupported journal schema version {version} (max {CURRENT_SCHEMA_VERSION})"
            )));
        }
        if version < 1 {
            self.conn
                .execute_batch(
                    "BEGIN;
                     CREATE TABLE IF NOT EXISTS transfers (
                         transfer_id TEXT PRIMARY KEY,
                         peer_id TEXT NOT NULL,
                         direction TEXT NOT NULL,
                         state TEXT NOT NULL,
                         manifest_hash TEXT NOT NULL,
                         destination_root TEXT,
                         updated_at_ms INTEGER NOT NULL
                     );
                     CREATE TABLE IF NOT EXISTS transfer_files (
                         entry_id INTEGER PRIMARY KEY AUTOINCREMENT,
                         transfer_id TEXT NOT NULL REFERENCES transfers(transfer_id) ON DELETE CASCADE,
                         relative_path TEXT NOT NULL,
                         entry_type TEXT NOT NULL,
                         size_bytes INTEGER NOT NULL,
                         chunk_size INTEGER NOT NULL,
                         chunk_count INTEGER NOT NULL,
                         expected_blake3 TEXT,
                         source_mtime_ms INTEGER,
                         UNIQUE(transfer_id, relative_path)
                     );
                     CREATE TABLE IF NOT EXISTS chunk_receipts (
                         entry_id INTEGER NOT NULL REFERENCES transfer_files(entry_id) ON DELETE CASCADE,
                         chunk_index INTEGER NOT NULL,
                         chunk_hash TEXT NOT NULL,
                         durability_state TEXT NOT NULL,
                         lease_generation INTEGER NOT NULL,
                         PRIMARY KEY (entry_id, chunk_index)
                     );
                     CREATE TABLE IF NOT EXISTS transfer_sessions (
                         session_id TEXT PRIMARY KEY,
                         transfer_id TEXT NOT NULL REFERENCES transfers(transfer_id) ON DELETE CASCADE,
                         peer_fingerprint TEXT NOT NULL,
                         created_at_ms INTEGER NOT NULL,
                         revoked INTEGER NOT NULL DEFAULT 0
                     );
                     CREATE TABLE IF NOT EXISTS destination_mappings (
                         transfer_id TEXT NOT NULL REFERENCES transfers(transfer_id) ON DELETE CASCADE,
                         root_id INTEGER NOT NULL,
                         source_label TEXT NOT NULL,
                         dest_path TEXT NOT NULL,
                         PRIMARY KEY (transfer_id, root_id)
                     );
                     CREATE TABLE IF NOT EXISTS transfer_errors (
                         error_id INTEGER PRIMARY KEY AUTOINCREMENT,
                         transfer_id TEXT NOT NULL REFERENCES transfers(transfer_id) ON DELETE CASCADE,
                         code TEXT NOT NULL,
                         message_redacted TEXT NOT NULL,
                         created_at_ms INTEGER NOT NULL
                     );
                     CREATE TABLE IF NOT EXISTS recovery_metadata (
                         transfer_id TEXT PRIMARY KEY REFERENCES transfers(transfer_id) ON DELETE CASCADE,
                         staging_path TEXT,
                         volume_label TEXT,
                         last_verified_at_ms INTEGER NOT NULL,
                         source_changed INTEGER NOT NULL DEFAULT 0
                     );
                     CREATE INDEX IF NOT EXISTS idx_files_transfer ON transfer_files(transfer_id, entry_id);
                     PRAGMA user_version = 1;
                     COMMIT;",
                )
                .map_err(db_err)?;
        }
        if version < 2 {
            // Forward-only migration preserving all existing recoverable v1 rows.
            self.conn
                .execute_batch(
                    "BEGIN;
                     ALTER TABLE transfer_files ADD COLUMN staging_path TEXT;
                     PRAGMA user_version = 2;
                     COMMIT;",
                )
                .map_err(db_err)?;
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn upsert_transfer(
        &self,
        transfer_id: &str,
        peer_id: &str,
        direction: &str,
        state: &str,
        manifest_hash: &str,
        destination_root: Option<&str>,
        updated_at_ms: i64,
    ) -> Result<(), NexFuseError> {
        self.conn
            .execute(
                "INSERT INTO transfers (transfer_id, peer_id, direction, state, manifest_hash, destination_root, updated_at_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                 ON CONFLICT(transfer_id) DO UPDATE SET
                   state = excluded.state,
                   manifest_hash = excluded.manifest_hash,
                   destination_root = excluded.destination_root,
                   updated_at_ms = excluded.updated_at_ms",
                params![transfer_id, peer_id, direction, state, manifest_hash, destination_root, updated_at_ms],
            )
            .map_err(db_err)?;
        Ok(())
    }

    pub fn set_transfer_state(
        &self,
        transfer_id: &str,
        state: &str,
        updated_at_ms: i64,
    ) -> Result<(), NexFuseError> {
        self.conn
            .execute(
                "UPDATE transfers SET state = ?2, updated_at_ms = ?3 WHERE transfer_id = ?1",
                params![transfer_id, state, updated_at_ms],
            )
            .map_err(db_err)?;
        Ok(())
    }

    pub fn validate_manifest_hash(
        &self,
        transfer_id: &str,
        expected_manifest_hash: &str,
    ) -> Result<(), NexFuseError> {
        let stored: Option<String> = self
            .conn
            .query_row(
                "SELECT manifest_hash FROM transfers WHERE transfer_id = ?1",
                params![transfer_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(db_err)?;
        match stored {
            Some(h) if h == expected_manifest_hash => Ok(()),
            Some(h) => Err(NexFuseError::IntegrityMismatch {
                expected: expected_manifest_hash.to_string(),
                actual: h,
            }),
            None => Err(NexFuseError::Rejected(format!(
                "unknown transfer_id for resume: {transfer_id}"
            ))),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn upsert_file(
        &self,
        transfer_id: &str,
        relative_path: &str,
        entry_type: &str,
        size_bytes: u64,
        chunk_size: usize,
        chunk_count: u64,
        expected_blake3: Option<&str>,
        source_mtime_ms: Option<i64>,
    ) -> Result<i64, NexFuseError> {
        self.conn
            .execute(
                "INSERT INTO transfer_files (transfer_id, relative_path, entry_type, size_bytes, chunk_size, chunk_count, expected_blake3, source_mtime_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                 ON CONFLICT(transfer_id, relative_path) DO UPDATE SET
                   size_bytes = excluded.size_bytes,
                   chunk_size = excluded.chunk_size,
                   chunk_count = excluded.chunk_count,
                   expected_blake3 = excluded.expected_blake3,
                   source_mtime_ms = excluded.source_mtime_ms",
                params![
                    transfer_id,
                    relative_path,
                    entry_type,
                    size_bytes as i64,
                    chunk_size as i64,
                    chunk_count as i64,
                    expected_blake3,
                    source_mtime_ms
                ],
            )
            .map_err(db_err)?;
        let id: i64 = self
            .conn
            .query_row(
                "SELECT entry_id FROM transfer_files WHERE transfer_id = ?1 AND relative_path = ?2",
                params![transfer_id, relative_path],
                |row| row.get(0),
            )
            .map_err(db_err)?;
        Ok(id)
    }

    /// Commits a bounded batch of verified, ALREADY-FLUSHED chunks inside a single SQLite transaction.
    pub fn commit_durable_chunk_batch(
        &mut self,
        entry_id: i64,
        chunks: &[(u64, &str, u64)],
    ) -> Result<usize, NexFuseError> {
        let tx = self.conn.transaction().map_err(db_err)?;
        let mut inserted = 0usize;
        {
            let mut stmt = tx
                .prepare_cached(
                    "INSERT INTO chunk_receipts (entry_id, chunk_index, chunk_hash, durability_state, lease_generation)
                     VALUES (?1, ?2, ?3, 'durable', ?4)
                     ON CONFLICT(entry_id, chunk_index) DO NOTHING",
                )
                .map_err(db_err)?;
            for &(idx, hash, gen) in chunks {
                let changed = stmt
                    .execute(params![entry_id, idx as i64, hash, gen as i64])
                    .map_err(db_err)?;
                inserted += changed;
            }
        }
        tx.commit().map_err(db_err)?;
        Ok(inserted)
    }

    pub fn durable_chunk_indices(&self, entry_id: i64) -> Result<HashSet<u64>, NexFuseError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT chunk_index FROM chunk_receipts WHERE entry_id = ?1 AND durability_state = 'durable'",
            )
            .map_err(db_err)?;
        let rows = stmt
            .query_map(params![entry_id], |row| row.get::<_, i64>(0))
            .map_err(db_err)?;
        let mut out = HashSet::new();
        for r in rows {
            out.insert(r.map_err(db_err)? as u64);
        }
        Ok(out)
    }

    /// Reconciles durable SQLite chunk receipts against an existing staging file after restart.
    pub fn reconcile_entry(
        &self,
        entry_id: i64,
        total_chunks: u64,
        staging_path: Option<&Path>,
    ) -> Result<ReconciliationReport, NexFuseError> {
        let (staging_exists, staging_size_bytes) = match staging_path {
            Some(p) if p.exists() => (true, std::fs::metadata(p)?.len()),
            _ => (false, 0),
        };
        let durable = if staging_exists || staging_path.is_none() {
            self.durable_chunk_indices(entry_id)?
        } else {
            // If staging file vanished (e.g., deleted/drive unplugged), do not claim durable progress.
            HashSet::new()
        };
        let missing_chunks: Vec<u64> = (0..total_chunks).filter(|i| !durable.contains(i)).collect();
        Ok(ReconciliationReport {
            entry_id,
            durable_chunks: durable,
            missing_chunks,
            staging_exists,
            staging_size_bytes,
        })
    }

    pub fn record_session(
        &self,
        session_id: &str,
        transfer_id: &str,
        peer_fingerprint: &str,
        created_at_ms: i64,
    ) -> Result<(), NexFuseError> {
        self.conn
            .execute(
                "INSERT INTO transfer_sessions (session_id, transfer_id, peer_fingerprint, created_at_ms, revoked)
                 VALUES (?1, ?2, ?3, ?4, 0)",
                params![session_id, transfer_id, peer_fingerprint, created_at_ms],
            )
            .map_err(db_err)?;
        Ok(())
    }

    pub fn verify_session_for_resume(
        &self,
        session_id: &str,
        peer_fingerprint: &str,
    ) -> Result<(), NexFuseError> {
        let row: Option<(String, i64)> = self
            .conn
            .query_row(
                "SELECT peer_fingerprint, revoked FROM transfer_sessions WHERE session_id = ?1",
                params![session_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(db_err)?;
        match row {
            Some((fp, 0)) if fp == peer_fingerprint => Ok(()),
            Some((_, 1)) => Err(NexFuseError::Rejected("session revoked".into())),
            Some(_) => Err(NexFuseError::Rejected(
                "peer fingerprint mismatch on resume".into(),
            )),
            None => Err(NexFuseError::Rejected("unknown session".into())),
        }
    }

    pub fn record_destination_mapping(
        &self,
        transfer_id: &str,
        root_id: i64,
        source_label: &str,
        dest_path: &str,
    ) -> Result<(), NexFuseError> {
        self.conn
            .execute(
                "INSERT OR REPLACE INTO destination_mappings (transfer_id, root_id, source_label, dest_path)
                 VALUES (?1, ?2, ?3, ?4)",
                params![transfer_id, root_id, source_label, dest_path],
            )
            .map_err(db_err)?;
        Ok(())
    }

    pub fn record_error(
        &self,
        transfer_id: &str,
        code: &str,
        message_redacted: &str,
        created_at_ms: i64,
    ) -> Result<(), NexFuseError> {
        self.conn
            .execute(
                "INSERT INTO transfer_errors (transfer_id, code, message_redacted, created_at_ms)
                 VALUES (?1, ?2, ?3, ?4)",
                params![transfer_id, code, message_redacted, created_at_ms],
            )
            .map_err(db_err)?;
        Ok(())
    }

    pub fn upsert_recovery_metadata(
        &self,
        transfer_id: &str,
        staging_path: Option<&str>,
        volume_label: Option<&str>,
        last_verified_at_ms: i64,
        source_changed: bool,
    ) -> Result<(), NexFuseError> {
        self.conn
            .execute(
                "INSERT INTO recovery_metadata (transfer_id, staging_path, volume_label, last_verified_at_ms, source_changed)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(transfer_id) DO UPDATE SET
                   staging_path = excluded.staging_path,
                   volume_label = excluded.volume_label,
                   last_verified_at_ms = excluded.last_verified_at_ms,
                   source_changed = excluded.source_changed",
                params![
                    transfer_id,
                    staging_path,
                    volume_label,
                    last_verified_at_ms,
                    if source_changed { 1 } else { 0 }
                ],
            )
            .map_err(db_err)?;
        Ok(())
    }

    /// Detects whether a source file changed since it was recorded in `transfer_files`.
    pub fn check_source_unchanged(
        &self,
        entry_id: i64,
        current_size: u64,
        current_mtime_ms: Option<i64>,
    ) -> Result<bool, NexFuseError> {
        let row: (i64, Option<i64>) = self
            .conn
            .query_row(
                "SELECT size_bytes, source_mtime_ms FROM transfer_files WHERE entry_id = ?1",
                params![entry_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(db_err)?;
        Ok(row.0 as u64 == current_size && row.1 == current_mtime_ms)
    }

    /// Fetches a bounded page of manifest entries ordered by `entry_id`.
    pub fn load_manifest_page(
        &self,
        transfer_id: &str,
        offset: i64,
        limit: i64,
    ) -> Result<Vec<JournalFileRow>, NexFuseError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT entry_id, transfer_id, relative_path, entry_type, size_bytes, chunk_size, chunk_count, expected_blake3, source_mtime_ms
                 FROM transfer_files
                 WHERE transfer_id = ?1
                 ORDER BY entry_id ASC
                 LIMIT ?2 OFFSET ?3",
            )
            .map_err(db_err)?;
        let rows = stmt
            .query_map(
                params![transfer_id, limit.clamp(1, 1000), offset.max(0)],
                |r| {
                    Ok(JournalFileRow {
                        entry_id: r.get(0)?,
                        transfer_id: r.get(1)?,
                        relative_path: r.get(2)?,
                        entry_type: r.get(3)?,
                        size_bytes: r.get::<_, i64>(4)? as u64,
                        chunk_size: r.get::<_, i64>(5)? as usize,
                        chunk_count: r.get::<_, i64>(6)? as u64,
                        expected_blake3: r.get(7)?,
                        source_mtime_ms: r.get(8)?,
                    })
                },
            )
            .map_err(db_err)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(db_err)?);
        }
        Ok(out)
    }

    /// Returns the current lifecycle state string for `transfer_id`, if present.
    pub fn get_transfer_state(&self, transfer_id: &str) -> Result<Option<String>, NexFuseError> {
        self.conn
            .query_row(
                "SELECT state FROM transfers WHERE transfer_id = ?1",
                params![transfer_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_err)
    }

    /// Returns `(destination_root, manifest_hash)` for a transfer if recorded.
    pub fn get_transfer_meta(
        &self,
        transfer_id: &str,
    ) -> Result<Option<(Option<String>, String)>, NexFuseError> {
        self.conn
            .query_row(
                "SELECT destination_root, manifest_hash FROM transfers WHERE transfer_id = ?1",
                params![transfer_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(db_err)
    }

    /// Lists transfers optionally filtered by lifecycle state.
    pub fn list_transfers(
        &self,
        state_filter: Option<&str>,
    ) -> Result<Vec<TransferListRow>, NexFuseError> {
        let mut out = Vec::new();
        if let Some(st) = state_filter {
            let mut stmt = self
                .conn
                .prepare(
                    "SELECT transfer_id, peer_id, direction, state, updated_at_ms
                     FROM transfers WHERE state = ?1 ORDER BY updated_at_ms DESC",
                )
                .map_err(db_err)?;
            let rows = stmt
                .query_map(params![st], |r| {
                    Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
                })
                .map_err(db_err)?;
            for r in rows {
                out.push(r.map_err(db_err)?);
            }
        } else {
            let mut stmt = self
                .conn
                .prepare(
                    "SELECT transfer_id, peer_id, direction, state, updated_at_ms
                     FROM transfers ORDER BY updated_at_ms DESC",
                )
                .map_err(db_err)?;
            let rows = stmt
                .query_map([], |r| {
                    Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
                })
                .map_err(db_err)?;
            for r in rows {
                out.push(r.map_err(db_err)?);
            }
        }
        Ok(out)
    }

    /// Validates and performs a legal lifecycle state transition.
    pub fn transition_state(
        &self,
        transfer_id: &str,
        next: TransferLifecycleState,
        updated_at_ms: i64,
    ) -> Result<(), NexFuseError> {
        let current_s: Option<String> = self
            .conn
            .query_row(
                "SELECT state FROM transfers WHERE transfer_id = ?1",
                params![transfer_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_err)?;
        let Some(curr_s) = current_s else {
            return Err(NexFuseError::Rejected(format!(
                "unknown transfer_id: {transfer_id}"
            )));
        };
        let curr = TransferLifecycleState::parse(&curr_s)
            .ok_or_else(|| NexFuseError::Protocol(format!("unknown stored state: {curr_s}")))?;
        if !curr.can_transition_to(next) {
            return Err(NexFuseError::Protocol(format!(
                "illegal transfer state transition: {} -> {}",
                curr.as_str(),
                next.as_str()
            )));
        }
        self.set_transfer_state(transfer_id, next.as_str(), updated_at_ms)
    }

    /// Sets per-file staging path for multi-file recovery isolation.
    pub fn set_file_staging_path(
        &self,
        entry_id: i64,
        staging_path: &str,
    ) -> Result<(), NexFuseError> {
        self.conn
            .execute(
                "UPDATE transfer_files SET staging_path = ?2 WHERE entry_id = ?1",
                params![entry_id, staging_path],
            )
            .map_err(db_err)?;
        Ok(())
    }

    /// Counts entries and durable chunks for a transfer (used by `transfers show`).
    pub fn transfer_summary(&self, transfer_id: &str) -> Result<(u64, u64, u64), NexFuseError> {
        let total_entries: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM transfer_files WHERE transfer_id = ?1",
                params![transfer_id],
                |r| r.get(0),
            )
            .map_err(db_err)?;
        let total_chunks: i64 = self
            .conn
            .query_row(
                "SELECT COALESCE(SUM(chunk_count), 0) FROM transfer_files WHERE transfer_id = ?1",
                params![transfer_id],
                |r| r.get(0),
            )
            .map_err(db_err)?;
        let durable_chunks: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM chunk_receipts r
                 JOIN transfer_files f ON f.entry_id = r.entry_id
                 WHERE f.transfer_id = ?1 AND r.durability_state = 'durable'",
                params![transfer_id],
                |r| r.get(0),
            )
            .map_err(db_err)?;
        Ok((
            total_entries as u64,
            total_chunks as u64,
            durable_chunks as u64,
        ))
    }

    /// Deletes only journal metadata for a cancelled transfer (never touches user files).
    pub fn delete_transfer(&self, transfer_id: &str) -> Result<(), NexFuseError> {
        self.conn
            .execute(
                "DELETE FROM transfers WHERE transfer_id = ?1",
                params![transfer_id],
            )
            .map_err(db_err)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use uuid::Uuid;

    #[test]
    fn durable_journal_persists_across_reopen_and_reconciles() {
        let dir = std::env::temp_dir().join(format!("nexfuse_journal_{}", Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let db_path = dir.join("recovery.db");
        let stg_path = dir.join("file.nexfuse.part");
        fs::write(&stg_path, vec![0u8; 8192]).unwrap();

        let entry_id = {
            let mut j = TransferJournal::open(&db_path).unwrap();
            j.upsert_transfer(
                "t1",
                "peer-a",
                "recv",
                "Transferring",
                "mhash1",
                Some("D:\\Rx"),
                100,
            )
            .unwrap();
            j.record_session("s1", "t1", "fp-abc", 100).unwrap();
            j.record_destination_mapping("t1", 1, "Games", "D:\\Rx\\Games")
                .unwrap();
            let eid = j
                .upsert_file("t1", "a.bin", "file", 16384, 4096, 4, Some("h"), Some(999))
                .unwrap();
            let n = j
                .commit_durable_chunk_batch(eid, &[(0, "h0", 1), (2, "h2", 1)])
                .unwrap();
            assert_eq!(n, 2);
            // Idempotent repeat commit must not duplicate.
            assert_eq!(
                j.commit_durable_chunk_batch(eid, &[(0, "h0", 1)]).unwrap(),
                0
            );
            eid
        };

        // Simulate app restart by reopening the DB file from disk.
        let j2 = TransferJournal::open(&db_path).unwrap();
        j2.validate_manifest_hash("t1", "mhash1").unwrap();
        assert!(j2.validate_manifest_hash("t1", "wrong-hash").is_err());
        j2.verify_session_for_resume("s1", "fp-abc").unwrap();
        assert!(j2.verify_session_for_resume("s1", "wrong-fp").is_err());
        assert!(j2
            .check_source_unchanged(entry_id, 16384, Some(999))
            .unwrap());
        assert!(!j2
            .check_source_unchanged(entry_id, 16385, Some(999))
            .unwrap());

        let report = j2.reconcile_entry(entry_id, 4, Some(&stg_path)).unwrap();
        assert!(report.staging_exists);
        assert_eq!(report.missing_chunks, vec![1, 3]);

        // If staging file vanishes (drive unplugged), report all chunks missing.
        fs::remove_file(&stg_path).unwrap();
        let report2 = j2.reconcile_entry(entry_id, 4, Some(&stg_path)).unwrap();
        assert!(!report2.staging_exists);
        assert_eq!(report2.missing_chunks, vec![0, 1, 2, 3]);

        let _ = fs::remove_dir_all(&dir);
    }
}
