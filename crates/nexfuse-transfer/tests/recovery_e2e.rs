//! End-to-end durable crash recovery & resume verification tests.
//! Verifies that previously flushed + SQLite-committed chunks are reused after reopening
//! `TransferJournal` + `.nexfuse.part` at 10%, 50%, 90%, and 99% progress, and ONLY missing
//! chunks are retransmitted with exact final BLAKE3 equality and zero duplicate logical writes.

use nexfuse_core::blake3_hex;
use nexfuse_storage::hash_file_streaming;
use nexfuse_storage::journal::{TransferJournal, TransferLifecycleState};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use uuid::Uuid;

const TEST_CHUNK_SIZE: usize = 256 * 1024; // 256 KiB x 100 = 25 MiB (exact 1% granularity)

struct TempDirGuard(PathBuf);
impl TempDirGuard {
    fn new(prefix: &str) -> Self {
        let d = std::env::temp_dir().join(format!("{prefix}_{}", Uuid::new_v4()));
        fs::create_dir_all(&d).unwrap();
        Self(d)
    }
    fn path(&self) -> &Path {
        &self.0
    }
}
impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn run_resume_at_chunk(interrupt_after_chunks: u64, total_chunks: u64) {
    let work = TempDirGuard::new("nexfuse_resume");
    let total_bytes = total_chunks * TEST_CHUNK_SIZE as u64;
    let src_path = work.path().join("source.bin");
    let part_path = work.path().join("target.bin.nexfuse.part");
    let final_path = work.path().join("target.bin");
    let db_path = work.path().join("recovery.db");

    {
        let mut src = File::create(&src_path).unwrap();
        let mut block = vec![0u8; TEST_CHUNK_SIZE];
        for c in 0..total_chunks {
            block.fill(((c * 37) % 251) as u8);
            src.write_all(&block).unwrap();
        }
        src.sync_all().unwrap();
    }
    let (_, expected_hash) = hash_file_streaming(&src_path).unwrap();

    // Run 1: write & durably commit `interrupt_after_chunks`, then simulate abrupt exit.
    let (entry_id, reused_bytes) = {
        let mut j = TransferJournal::open(&db_path).unwrap();
        j.upsert_transfer(
            "tx-r",
            "peer-a",
            "recv",
            TransferLifecycleState::Transferring.as_str(),
            &expected_hash,
            Some(&work.path().to_string_lossy()),
            1,
        )
        .unwrap();
        let eid = j
            .upsert_file(
                "tx-r",
                "target.bin",
                "file",
                total_bytes,
                TEST_CHUNK_SIZE,
                total_chunks,
                Some(&expected_hash),
                Some(1234),
            )
            .unwrap();
        j.set_file_staging_path(eid, &part_path.to_string_lossy())
            .unwrap();

        let mut src = File::open(&src_path).unwrap();
        let mut part = OpenOptions::new()
            .create(true)
            .read(true)
            .write(true)
            .truncate(true)
            .open(&part_path)
            .unwrap();
        let mut buf = vec![0u8; TEST_CHUNK_SIZE];
        let mut committed = Vec::new();
        for idx in 0..interrupt_after_chunks {
            src.read_exact(&mut buf).unwrap();
            let h = blake3_hex(&buf);
            part.seek(SeekFrom::Start(idx * TEST_CHUNK_SIZE as u64))
                .unwrap();
            part.write_all(&buf).unwrap();
            part.sync_data().unwrap(); // Flush BEFORE commit.
            committed.push((idx, h, 1u64));
        }
        let refs: Vec<(u64, &str, u64)> = committed
            .iter()
            .map(|(i, h, g)| (*i, h.as_str(), *g))
            .collect();
        let n = j.commit_durable_chunk_batch(eid, &refs).unwrap();
        assert_eq!(n as u64, interrupt_after_chunks);
        j.transition_state("tx-r", TransferLifecycleState::Interrupted, 2)
            .unwrap();
        (eid, interrupt_after_chunks * TEST_CHUNK_SIZE as u64)
    };

    // Run 2: reopen journal from disk, reconcile against staging file, resume ONLY missing chunks.
    let mut j2 = TransferJournal::open(&db_path).unwrap();
    j2.validate_manifest_hash("tx-r", &expected_hash).unwrap();
    j2.transition_state("tx-r", TransferLifecycleState::Recovering, 3)
        .unwrap();
    let rec = j2
        .reconcile_entry(entry_id, total_chunks, Some(&part_path))
        .unwrap();
    assert!(rec.staging_exists);
    assert_eq!(rec.durable_chunks.len() as u64, interrupt_after_chunks);
    assert_eq!(
        rec.missing_chunks.len() as u64,
        total_chunks - interrupt_after_chunks
    );

    let mut retransmitted_bytes = 0u64;
    {
        let mut src = File::open(&src_path).unwrap();
        let mut part = OpenOptions::new()
            .read(true)
            .write(true)
            .open(&part_path)
            .unwrap();
        let mut buf = vec![0u8; TEST_CHUNK_SIZE];
        j2.transition_state("tx-r", TransferLifecycleState::Transferring, 4)
            .unwrap();
        for idx in rec.missing_chunks {
            let offset = idx * TEST_CHUNK_SIZE as u64;
            src.seek(SeekFrom::Start(offset)).unwrap();
            src.read_exact(&mut buf).unwrap();
            let h = blake3_hex(&buf);
            part.seek(SeekFrom::Start(offset)).unwrap();
            part.write_all(&buf).unwrap();
            part.sync_data().unwrap();
            j2.commit_durable_chunk_batch(entry_id, &[(idx, h.as_str(), 2)])
                .unwrap();
            retransmitted_bytes += buf.len() as u64;
        }
    }

    assert_eq!(reused_bytes + retransmitted_bytes, total_bytes);
    assert_eq!(
        retransmitted_bytes,
        (total_chunks - interrupt_after_chunks) * TEST_CHUNK_SIZE as u64
    );

    j2.transition_state("tx-r", TransferLifecycleState::Verifying, 5)
        .unwrap();
    let (actual_sz, actual_hash) = hash_file_streaming(&part_path).unwrap();
    assert_eq!(actual_sz, total_bytes);
    assert_eq!(actual_hash, expected_hash);
    fs::rename(&part_path, &final_path).unwrap();
    j2.transition_state("tx-r", TransferLifecycleState::Completed, 6)
        .unwrap();
    assert_eq!(j2.transfer_summary("tx-r").unwrap().2, total_chunks);
}

#[test]
fn resumes_cleanly_from_10_50_90_99_percent_durable_progress() {
    run_resume_at_chunk(10, 100); // 10%
    run_resume_at_chunk(50, 100); // 50%
    run_resume_at_chunk(90, 100); // 90%
    run_resume_at_chunk(99, 100); // 99%
}
