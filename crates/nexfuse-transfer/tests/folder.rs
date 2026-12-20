//! Real end-to-end **multipath** recursive folder transfer integration test (`127.0.0.1` loopback).
//! Verifies 2 concurrent `PATH_JOIN` connections share one `DrrWorkQueue` transferring mixed
//! small-file batches and a `16 MiB` nested large file (`4 x 4 MiB` chunks), plus Gujarati/Hindi
//! Unicode, empty dirs, zero-byte files, duplicate basenames, 50-level nesting, and exact BLAKE3.

use nexfuse_core::{DEFAULT_CHUNK_SIZE, DEFAULT_STORAGE_SAFETY_MARGIN};
use nexfuse_storage::hash_file_streaming;
use nexfuse_transfer::folder::{
    receive_folder, send_folder, FolderReceiveOptions, FolderSendOptions,
};
use nexfuse_transfer::multipath::MultipathWorkerSpec;
use std::collections::BTreeMap;
use std::fs;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use tokio::sync::oneshot;
use uuid::Uuid;
use walkdir::WalkDir;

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

fn inventory(root: &Path) -> (BTreeMap<String, (u64, String)>, Vec<String>) {
    let mut files = BTreeMap::new();
    let mut dirs = Vec::new();
    for entry in WalkDir::new(root).follow_links(false) {
        let e = entry.unwrap();
        if e.path() == root {
            continue;
        }
        let rel = e
            .path()
            .strip_prefix(root)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        if e.file_type().is_dir() {
            dirs.push(rel);
        } else {
            let (sz, hash) = hash_file_streaming(e.path()).unwrap();
            files.insert(rel, (sz, hash));
        }
    }
    dirs.sort();
    (files, dirs)
}

#[tokio::test]
async fn multipath_recursive_folder_transfer_matches_full_source_inventory() {
    let work = TempDirGuard::new("nexfuse_mp_folder_e2e");
    let src_root = work.path().join("my_bundle");
    let dst_parent = work.path().join("rx");
    fs::create_dir_all(&src_root).unwrap();
    fs::create_dir_all(&dst_parent).unwrap();

    // 100 small files
    for i in 0..100 {
        fs::write(src_root.join(format!("s_{i}.txt")), format!("payload-{i}")).unwrap();
    }
    // Zero-byte file + empty directories
    fs::write(src_root.join("zero.bin"), b"").unwrap();
    fs::create_dir_all(src_root.join("empty_one")).unwrap();
    fs::create_dir_all(src_root.join("empty_two")).unwrap();
    // Unicode (Gujarati & Hindi) filenames
    fs::write(src_root.join("ગુજરાતી_ફાઇલ.txt"), "નમસ્તે".as_bytes()).unwrap();
    fs::write(src_root.join("हिन्दी_फ़ाइल.txt"), "नमस्ते".as_bytes()).unwrap();
    // Duplicate basenames in different directories
    fs::create_dir_all(src_root.join("dir_a")).unwrap();
    fs::create_dir_all(src_root.join("dir_b")).unwrap();
    fs::write(src_root.join("dir_a").join("same.txt"), b"alpha").unwrap();
    fs::write(src_root.join("dir_b").join("same.txt"), b"beta").unwrap();
    // 50-level nested directory
    let mut deep = src_root.clone();
    for i in 0..50 {
        deep = deep.join(format!("d{i}"));
    }
    fs::create_dir_all(&deep).unwrap();
    fs::write(deep.join("deep_leaf.bin"), b"deep-ok").unwrap();
    // 16 MiB large chunked file inside nested directory (4 x 4 MiB chunks across multipath!)
    let large_dir = src_root.join("assets").join("large");
    fs::create_dir_all(&large_dir).unwrap();
    let large: Vec<u8> = (0..(16 * 1024 * 1024)).map(|i| (i % 251) as u8).collect();
    fs::write(large_dir.join("large_chunked.bin"), &large).unwrap();

    let (ready_tx, ready_rx) = oneshot::channel::<(SocketAddr, String)>();
    let rx_journal = work.path().join("rx.db");
    let tx_journal = work.path().join("tx.db");
    let dst_parent_c = dst_parent.clone();
    let recv_task = tokio::spawn(async move {
        receive_folder(
            FolderReceiveOptions {
                bind_addr: "127.0.0.1:0".parse().unwrap(),
                dest_dir: dst_parent_c,
                journal_path: rx_journal,
                safety_margin: DEFAULT_STORAGE_SAFETY_MARGIN,
                subject_alt_names: vec!["localhost".into(), "127.0.0.1".into()],
            },
            |addr, fp| {
                let _ = ready_tx.send((addr, fp));
            },
            |_offer| true,
        )
        .await
    });

    let (addr, fp) = ready_rx.await.unwrap();
    let paths = vec![
        MultipathWorkerSpec {
            path_id: "mp-folder-0".into(),
            bind_ip: Some("127.0.0.1".parse().unwrap()),
            interface_index: None,
            target_addr: Some(addr),
            throttle_bps: None,
            latency_ms: 0,
            fail_after_chunks: None,
        },
        MultipathWorkerSpec {
            path_id: "mp-folder-1".into(),
            bind_ip: Some("127.0.0.1".parse().unwrap()),
            interface_index: None,
            target_addr: Some(addr),
            throttle_bps: None,
            latency_ms: 0,
            fail_after_chunks: None,
        },
    ];
    let send_report = send_folder(FolderSendOptions {
        target_addr: addr,
        server_name: "127.0.0.1".into(),
        expected_fingerprint: fp,
        source_dir: src_root.clone(),
        journal_path: tx_journal,
        chunk_size: DEFAULT_CHUNK_SIZE,
        paths,
    })
    .await
    .unwrap();

    let recv_report = recv_task.await.unwrap().unwrap();
    assert!(send_report.small_batches >= 1);
    assert!(send_report.drr_small_dispatched >= 1);
    assert!(send_report.drr_large_dispatched >= 4);
    assert_eq!(send_report.per_path.len(), 2);
    let total_worker_bytes: u64 = send_report
        .per_path
        .iter()
        .map(|m| m.bytes_transferred)
        .sum();
    assert_eq!(total_worker_bytes, send_report.bytes);
    assert_eq!(send_report.files, recv_report.files);
    assert_eq!(send_report.bytes, recv_report.bytes);
    assert_eq!(recv_report.duplicates_ignored, 0);

    let (src_files, src_dirs) = inventory(&src_root);
    let (dst_files, dst_dirs) = inventory(&recv_report.output_root);
    assert_eq!(src_dirs, dst_dirs);
    assert_eq!(src_files, dst_files);
}
