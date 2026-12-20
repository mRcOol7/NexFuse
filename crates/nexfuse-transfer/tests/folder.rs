//! Real end-to-end recursive folder transfer integration test (`127.0.0.1` loopback).
//! Verifies source vs. destination inventory: files, dirs, empty dirs, zero-byte, Unicode
//! (Gujarati + Hindi), duplicate basenames, 50-level nesting, small-file batching, and
//! chunked large file BLAKE3 equality.

use nexfuse_core::{DEFAULT_CHUNK_SIZE, DEFAULT_STORAGE_SAFETY_MARGIN};
use nexfuse_storage::hash_file_streaming;
use nexfuse_transfer::folder::{
    receive_folder, send_folder, FolderReceiveOptions, FolderSendOptions,
};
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
async fn recursive_folder_transfer_matches_full_source_inventory() {
    let work = TempDirGuard::new("nexfuse_folder_e2e");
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
    // Large chunked file (> 4 MiB)
    let large: Vec<u8> = (0..(5 * 1024 * 1024 + 17))
        .map(|i| (i % 251) as u8)
        .collect();
    fs::write(src_root.join("large_chunked.bin"), &large).unwrap();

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
    let send_report = send_folder(FolderSendOptions {
        target_addr: addr,
        server_name: "127.0.0.1".into(),
        expected_fingerprint: fp,
        source_dir: src_root.clone(),
        journal_path: tx_journal,
        chunk_size: DEFAULT_CHUNK_SIZE,
    })
    .await
    .unwrap();

    let recv_report = recv_task.await.unwrap().unwrap();
    assert!(
        send_report.small_batches >= 1,
        "small-file batching must be used on the wire"
    );
    assert_eq!(send_report.files, recv_report.files);
    assert_eq!(send_report.bytes, recv_report.bytes);

    let (src_files, src_dirs) = inventory(&src_root);
    let (dst_files, dst_dirs) = inventory(&recv_report.output_root);
    assert_eq!(src_dirs, dst_dirs);
    assert_eq!(src_files, dst_files);
}
