//! Loopback (`127.0.0.1`) integration tests for the Phase 1 single-path TLS transfer engine.
//! These are single-machine functional tests — NOT physical-device or multipath benchmarks.

use nexfuse_core::{NexFuseError, DEFAULT_CHUNK_SIZE, DEFAULT_STORAGE_SAFETY_MARGIN};
use nexfuse_storage::hash_file_streaming;
use nexfuse_transfer::single_path::{receive_once, send_file, ReceiveOptions, SendOptions};
use std::fs::{self, File};
use std::io::Write;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use tokio::sync::oneshot;
use uuid::Uuid;

struct TempDirGuard(PathBuf);

impl TempDirGuard {
    fn new(prefix: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("{prefix}_{}", Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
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

fn create_deterministic_file(path: &Path, size: usize) {
    let mut file = File::create(path).unwrap();
    let pattern: Vec<u8> = (0..64 * 1024).map(|i| (i % 251) as u8).collect();
    let mut remaining = size;
    while remaining > 0 {
        let n = remaining.min(pattern.len());
        file.write_all(&pattern[..n]).unwrap();
        remaining -= n;
    }
    file.sync_all().unwrap();
}

async fn run_roundtrip(name: &str, size: usize) {
    let src_dir = TempDirGuard::new("nexfuse_src");
    let dst_dir = TempDirGuard::new("nexfuse_dst");
    let src_file = src_dir.path().join(name);
    create_deterministic_file(&src_file, size);
    let (expected_size, expected_hash) = hash_file_streaming(&src_file).unwrap();

    let (ready_tx, ready_rx) = oneshot::channel::<(SocketAddr, String)>();
    let dst_path = dst_dir.path().to_path_buf();
    let recv_task = tokio::spawn(async move {
        let opts = ReceiveOptions {
            bind_addr: "127.0.0.1:0".parse().unwrap(),
            dest_dir: dst_path,
            device_name: "test-recv".into(),
            overwrite: true,
            safety_margin: DEFAULT_STORAGE_SAFETY_MARGIN,
            #[cfg(feature = "test-hooks")]
            simulated_available_bytes: None,
            subject_alt_names: vec!["localhost".into(), "127.0.0.1".into()],
        };
        receive_once(
            opts,
            |addr, fp| {
                let _ = ready_tx.send((addr, fp));
            },
            |_offer| true,
            |_progress| {},
        )
        .await
    });

    let (addr, fp) = ready_rx.await.unwrap();
    let send_opts = SendOptions {
        target_addr: addr,
        server_name: "127.0.0.1".into(),
        expected_fingerprint: fp,
        file_path: src_file,
        device_name: "test-send".into(),
        chunk_size: DEFAULT_CHUNK_SIZE,
        #[cfg(feature = "test-hooks")]
        corrupt_chunk_index: None,
    };
    let send_report = send_file(send_opts, |_p| {}).await.unwrap();
    let recv_report = recv_task.await.unwrap().unwrap();

    assert_eq!(send_report.bytes_sent, expected_size);
    assert_eq!(recv_report.bytes_received, expected_size);
    assert_eq!(send_report.verified_blake3, expected_hash);
    assert_eq!(recv_report.verified_blake3, expected_hash);
    let (actual_size, actual_hash) = hash_file_streaming(&recv_report.output_path).unwrap();
    assert_eq!(actual_size, expected_size);
    assert_eq!(actual_hash, expected_hash);
}

#[tokio::test]
async fn transfers_empty_file() {
    run_roundtrip("empty.bin", 0).await;
}

#[tokio::test]
async fn transfers_1kb_file() {
    run_roundtrip("one_kb.bin", 1024).await;
}

#[tokio::test]
async fn transfers_1mb_file() {
    run_roundtrip("one_mb.bin", 1024 * 1024).await;
}

#[tokio::test]
async fn transfers_4mib_exact_chunk() {
    run_roundtrip("four_mib.bin", DEFAULT_CHUNK_SIZE).await;
}

#[tokio::test]
async fn transfers_10mb_multi_chunk() {
    run_roundtrip("ten_mb.bin", 10 * 1024 * 1024).await;
}

#[tokio::test]
async fn transfers_100mb_multi_chunk() {
    run_roundtrip("hundred_mb.bin", 100 * 1024 * 1024).await;
}

#[cfg(feature = "test-hooks")]
#[tokio::test]
async fn rejects_corrupted_chunk_and_cleans_staging() {
    let src_dir = TempDirGuard::new("nexfuse_corrupt_src");
    let dst_dir = TempDirGuard::new("nexfuse_corrupt_dst");
    let src_file = src_dir.path().join("data.bin");
    create_deterministic_file(&src_file, 6 * 1024 * 1024);

    let (ready_tx, ready_rx) = oneshot::channel::<(SocketAddr, String)>();
    let dst_path = dst_dir.path().to_path_buf();
    let recv_task = tokio::spawn(async move {
        let opts = ReceiveOptions {
            bind_addr: "127.0.0.1:0".parse().unwrap(),
            dest_dir: dst_path,
            device_name: "test-recv".into(),
            overwrite: true,
            safety_margin: DEFAULT_STORAGE_SAFETY_MARGIN,
            #[cfg(feature = "test-hooks")]
            simulated_available_bytes: None,
            subject_alt_names: vec!["localhost".into(), "127.0.0.1".into()],
        };
        receive_once(
            opts,
            |addr, fp| {
                let _ = ready_tx.send((addr, fp));
            },
            |_offer| true,
            |_| {},
        )
        .await
    });

    let (addr, fp) = ready_rx.await.unwrap();
    let send_res = send_file(
        SendOptions {
            target_addr: addr,
            server_name: "127.0.0.1".into(),
            expected_fingerprint: fp,
            file_path: src_file,
            device_name: "test-send".into(),
            chunk_size: DEFAULT_CHUNK_SIZE,
            corrupt_chunk_index: Some(1),
        },
        |_| {},
    )
    .await;

    let recv_res = recv_task.await.unwrap();
    assert!(send_res.is_err());
    assert!(matches!(
        recv_res,
        Err(NexFuseError::IntegrityMismatch { .. })
    ));
    assert!(!dst_dir.path().join("data.bin").exists());
    assert_eq!(fs::read_dir(dst_dir.path()).unwrap().count(), 0);
}

#[tokio::test]
async fn rejects_wrong_tls_fingerprint() {
    let src_dir = TempDirGuard::new("nexfuse_tls_src");
    let dst_dir = TempDirGuard::new("nexfuse_tls_dst");
    let src_file = src_dir.path().join("secret.bin");
    create_deterministic_file(&src_file, 1024);

    let (ready_tx, ready_rx) = oneshot::channel::<(SocketAddr, String)>();
    let dst_path = dst_dir.path().to_path_buf();
    let recv_task = tokio::spawn(async move {
        let opts = ReceiveOptions {
            bind_addr: "127.0.0.1:0".parse().unwrap(),
            dest_dir: dst_path,
            device_name: "test-recv".into(),
            overwrite: true,
            safety_margin: DEFAULT_STORAGE_SAFETY_MARGIN,
            #[cfg(feature = "test-hooks")]
            simulated_available_bytes: None,
            subject_alt_names: vec!["localhost".into(), "127.0.0.1".into()],
        };
        receive_once(
            opts,
            |addr, fp| {
                let _ = ready_tx.send((addr, fp));
            },
            |_offer| true,
            |_| {},
        )
        .await
    });

    let (addr, _real_fp) = ready_rx.await.unwrap();
    let bad_fp = "0".repeat(64);
    let send_res = send_file(
        SendOptions {
            target_addr: addr,
            server_name: "127.0.0.1".into(),
            expected_fingerprint: bad_fp,
            file_path: src_file,
            device_name: "test-send".into(),
            chunk_size: DEFAULT_CHUNK_SIZE,
            #[cfg(feature = "test-hooks")]
            corrupt_chunk_index: None,
        },
        |_| {},
    )
    .await;

    assert!(matches!(send_res, Err(NexFuseError::Tls(_))));
    let _ = recv_task.await;
    assert!(!dst_dir.path().join("secret.bin").exists());
}

#[tokio::test]
async fn rejects_receiver_decline() {
    let src_dir = TempDirGuard::new("nexfuse_rej_src");
    let dst_dir = TempDirGuard::new("nexfuse_rej_dst");
    let src_file = src_dir.path().join("declined.bin");
    create_deterministic_file(&src_file, 2048);

    let (ready_tx, ready_rx) = oneshot::channel::<(SocketAddr, String)>();
    let dst_path = dst_dir.path().to_path_buf();
    let recv_task = tokio::spawn(async move {
        let opts = ReceiveOptions {
            bind_addr: "127.0.0.1:0".parse().unwrap(),
            dest_dir: dst_path,
            device_name: "test-recv".into(),
            overwrite: true,
            safety_margin: DEFAULT_STORAGE_SAFETY_MARGIN,
            #[cfg(feature = "test-hooks")]
            simulated_available_bytes: None,
            subject_alt_names: vec!["localhost".into(), "127.0.0.1".into()],
        };
        receive_once(
            opts,
            |addr, fp| {
                let _ = ready_tx.send((addr, fp));
            },
            |_offer| false,
            |_| {},
        )
        .await
    });

    let (addr, fp) = ready_rx.await.unwrap();
    let send_res = send_file(
        SendOptions {
            target_addr: addr,
            server_name: "127.0.0.1".into(),
            expected_fingerprint: fp,
            file_path: src_file,
            device_name: "test-send".into(),
            chunk_size: DEFAULT_CHUNK_SIZE,
            #[cfg(feature = "test-hooks")]
            corrupt_chunk_index: None,
        },
        |_| {},
    )
    .await;

    let recv_res = recv_task.await.unwrap();
    assert!(matches!(send_res, Err(NexFuseError::Rejected(_))));
    assert!(matches!(recv_res, Err(NexFuseError::Rejected(_))));
    assert!(!dst_dir.path().join("declined.bin").exists());
}

#[cfg(feature = "test-hooks")]
#[tokio::test]
async fn rejects_insufficient_storage_simulation() {
    let src_dir = TempDirGuard::new("nexfuse_space_src");
    let dst_dir = TempDirGuard::new("nexfuse_space_dst");
    let src_file = src_dir.path().join("big.bin");
    create_deterministic_file(&src_file, 1024 * 1024);

    let (ready_tx, ready_rx) = oneshot::channel::<(SocketAddr, String)>();
    let dst_path = dst_dir.path().to_path_buf();
    let recv_task = tokio::spawn(async move {
        let opts = ReceiveOptions {
            bind_addr: "127.0.0.1:0".parse().unwrap(),
            dest_dir: dst_path,
            device_name: "test-recv".into(),
            overwrite: true,
            safety_margin: DEFAULT_STORAGE_SAFETY_MARGIN,
            simulated_available_bytes: Some(512 * 1024),
            subject_alt_names: vec!["localhost".into(), "127.0.0.1".into()],
        };
        receive_once(
            opts,
            |addr, fp| {
                let _ = ready_tx.send((addr, fp));
            },
            |_offer| true,
            |_| {},
        )
        .await
    });

    let (addr, fp) = ready_rx.await.unwrap();
    let send_res = send_file(
        SendOptions {
            target_addr: addr,
            server_name: "127.0.0.1".into(),
            expected_fingerprint: fp,
            file_path: src_file,
            device_name: "test-send".into(),
            chunk_size: DEFAULT_CHUNK_SIZE,
            #[cfg(feature = "test-hooks")]
            corrupt_chunk_index: None,
        },
        |_| {},
    )
    .await;

    let recv_res = recv_task.await.unwrap();
    assert!(matches!(send_res, Err(NexFuseError::Rejected(_))));
    assert!(matches!(
        recv_res,
        Err(NexFuseError::InsufficientStorage { .. })
    ));
    assert!(!dst_dir.path().join("big.bin").exists());
}

#[tokio::test]
async fn rejects_invalid_destination_file_instead_of_dir() {
    let dir = TempDirGuard::new("nexfuse_invalid_dest");
    let file_path = dir.path().join("not_a_dir.txt");
    fs::write(&file_path, b"hello").unwrap();

    let opts = ReceiveOptions {
        bind_addr: "127.0.0.1:0".parse().unwrap(),
        dest_dir: file_path,
        device_name: "test-recv".into(),
        overwrite: true,
        safety_margin: DEFAULT_STORAGE_SAFETY_MARGIN,
        #[cfg(feature = "test-hooks")]
        simulated_available_bytes: None,
        subject_alt_names: vec!["localhost".into(), "127.0.0.1".into()],
    };
    let res = receive_once(opts, |_, _| {}, |_| true, |_| {}).await;
    assert!(matches!(res, Err(NexFuseError::InvalidPath(_))));
}

#[tokio::test]
async fn handles_interrupted_transfer_cleanly() {
    let src_dir = TempDirGuard::new("nexfuse_int_src");
    let dst_dir = TempDirGuard::new("nexfuse_int_dst");
    let src_file = src_dir.path().join("interrupted.bin");
    create_deterministic_file(&src_file, 1024 * 1024);

    let (ready_tx, ready_rx) = oneshot::channel::<(SocketAddr, String)>();
    let dst_path = dst_dir.path().to_path_buf();
    let recv_task = tokio::spawn(async move {
        let opts = ReceiveOptions {
            bind_addr: "127.0.0.1:0".parse().unwrap(),
            dest_dir: dst_path,
            device_name: "test-recv".into(),
            overwrite: true,
            safety_margin: DEFAULT_STORAGE_SAFETY_MARGIN,
            #[cfg(feature = "test-hooks")]
            simulated_available_bytes: None,
            subject_alt_names: vec!["localhost".into(), "127.0.0.1".into()],
        };
        receive_once(
            opts,
            |addr, fp| {
                let _ = ready_tx.send((addr, fp));
            },
            |_offer| true,
            |_| {},
        )
        .await
    });

    let (addr, _fp) = ready_rx.await.unwrap();
    // Connect raw TCP and immediately drop without sending HELLO/payload.
    let sock = tokio::net::TcpStream::connect(addr).await.unwrap();
    drop(sock);

    let recv_res = recv_task.await.unwrap();
    assert!(recv_res.is_err());
    assert!(!dst_dir.path().join("interrupted.bin").exists());
    assert_eq!(fs::read_dir(dst_dir.path()).unwrap().count(), 0);
}
