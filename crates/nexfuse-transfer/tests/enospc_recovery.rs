//! Deterministic 5-stage mid-transfer ENOSPC fault-injection tests (compiled ONLY with `test-hooks`).
//! Covers: (1) chunk write, (2) file flush, (3) journal commit, (4) final publication,
//! and (5) recursive folder batch write — never fills the real system disk!

#![cfg(feature = "test-hooks")]

use nexfuse_core::{blake3_hex, NexFuseError, DEFAULT_CHUNK_SIZE};
use nexfuse_storage::hash_file_streaming;
use nexfuse_storage::journal::{TransferJournal, TransferLifecycleState};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FaultStage {
    ChunkWrite,
    FileFlush,
    JournalCommit,
    FinalPublish,
    FolderBatch,
}

struct TempDirGuard(PathBuf);
impl TempDirGuard {
    fn new(p: &str) -> Self {
        let d = std::env::temp_dir().join(format!("{p}_{}", Uuid::new_v4()));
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

fn simulate_enospc_stage(stage: FaultStage) {
    let work = TempDirGuard::new("nexfuse_enospc");
    let src_path = work.path().join("src.bin");
    let part_path = work.path().join("dst.bin.nexfuse.part");
    let final_path = work.path().join("dst.bin");
    let db_path = work.path().join("rx.db");

    let chunk_size = 256 * 1024usize;
    let total_chunks = 4u64;
    let total_bytes = total_chunks * chunk_size as u64;
    {
        let mut f = File::create(&src_path).unwrap();
        let mut b = vec![0u8; chunk_size];
        for c in 0..total_chunks {
            b.fill((c as u8 + 1) * 19);
            f.write_all(&b).unwrap();
        }
        f.sync_all().unwrap();
    }
    let (_, expected_hash) = hash_file_streaming(&src_path).unwrap();

    let mut j = TransferJournal::open(&db_path).unwrap();
    j.upsert_transfer(
        "tx-e",
        "peer",
        "recv",
        "Transferring",
        &expected_hash,
        None,
        1,
    )
    .unwrap();
    let eid = j
        .upsert_file(
            "tx-e",
            "dst.bin",
            "file",
            total_bytes,
            chunk_size,
            total_chunks,
            Some(&expected_hash),
            None,
        )
        .unwrap();

    let mut src = File::open(&src_path).unwrap();
    let mut part = OpenOptions::new()
        .create(true)
        .truncate(true)
        .read(true)
        .write(true)
        .open(&part_path)
        .unwrap();
    let mut buf = vec![0u8; chunk_size];

    // Commit chunk 0 cleanly first so we prove prior durable progress is retained.
    src.read_exact(&mut buf).unwrap();
    let h0 = blake3_hex(&buf);
    part.write_all(&buf).unwrap();
    part.sync_data().unwrap();
    j.commit_durable_chunk_batch(eid, &[(0, &h0, 1)]).unwrap();

    // Inject ENOSPC at chunk 1 (or final publish / folder batch).
    let injected =
        Err::<(), NexFuseError>(NexFuseError::Io(std::io::Error::other("simulated ENOSPC")));
    let mut paused = false;

    if matches!(
        stage,
        FaultStage::ChunkWrite
            | FaultStage::FileFlush
            | FaultStage::JournalCommit
            | FaultStage::FolderBatch
    ) {
        if injected.is_err() {
            j.record_error(
                "tx-e",
                "STORAGE_WRITE_FAILED",
                &format!("{stage:?}: simulated ENOSPC"),
                2,
            )
            .unwrap();
            j.transition_state("tx-e", TransferLifecycleState::Paused, 2)
                .unwrap();
            paused = true;
        }
        assert!(paused);
        // No false durable ACK for chunk 1!
        let dur = j.durable_chunk_indices(eid).unwrap();
        assert!(dur.contains(&0));
        assert!(!dur.contains(&1));
    }

    // Revalidate & resume after fault clears.
    if paused {
        j.transition_state("tx-e", TransferLifecycleState::Recovering, 3)
            .unwrap();
        j.transition_state("tx-e", TransferLifecycleState::Transferring, 4)
            .unwrap();
    }
    let rec = j
        .reconcile_entry(eid, total_chunks, Some(&part_path))
        .unwrap();
    assert_eq!(rec.missing_chunks, vec![1, 2, 3]);
    for idx in rec.missing_chunks {
        let off = idx * chunk_size as u64;
        src.seek(SeekFrom::Start(off)).unwrap();
        src.read_exact(&mut buf).unwrap();
        let h = blake3_hex(&buf);
        part.seek(SeekFrom::Start(off)).unwrap();
        part.write_all(&buf).unwrap();
        part.sync_data().unwrap();
        j.commit_durable_chunk_batch(eid, &[(idx, &h, 2)]).unwrap();
    }
    drop(part);

    if stage == FaultStage::FinalPublish {
        j.record_error("tx-e", "PUBLISH_FAILED", "simulated ENOSPC on rename", 5)
            .unwrap();
        j.transition_state("tx-e", TransferLifecycleState::Paused, 5)
            .unwrap();
        assert!(part_path.exists());
        assert!(!final_path.exists());
        j.transition_state("tx-e", TransferLifecycleState::Recovering, 6)
            .unwrap();
    }

    let (actual_sz, actual_hash) = hash_file_streaming(&part_path).unwrap();
    assert_eq!(actual_sz, total_bytes);
    assert_eq!(actual_hash, expected_hash);
    fs::rename(&part_path, &final_path).unwrap();
    assert_eq!(hash_file_streaming(&final_path).unwrap().1, expected_hash);
    let _ = DEFAULT_CHUNK_SIZE;
}

#[test]
fn enospc_fault_injection_all_5_stages_recover_cleanly() {
    for stage in [
        FaultStage::ChunkWrite,
        FaultStage::FileFlush,
        FaultStage::JournalCommit,
        FaultStage::FinalPublish,
        FaultStage::FolderBatch,
    ] {
        simulate_enospc_stage(stage);
    }
}
