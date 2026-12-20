//! Simulated localhost (`127.0.0.1`) multipath TLS integration tests.
//! NOTE: Multiple localhost sockets prove protocol correctness, dynamic scheduling, failover,
//! and replay protection — NOT physical multi-interface bandwidth aggregation.

use nexfuse_core::{
    read_json_frame, write_json_frame, ControlMessage, DEFAULT_STORAGE_SAFETY_MARGIN,
    PROTOCOL_VERSION,
};
use nexfuse_storage::hash_file_streaming;
use nexfuse_transfer::multipath::{
    receive_multipath, send_multipath, MultipathReceiveOptions, MultipathSendOptions,
    MultipathWorkerSpec,
};
use nexfuse_transfer::tls::build_pinned_client_config;
use nexfuse_turbo::scheduler::SchedulingPolicy;
use rustls::pki_types::ServerName;
use std::fs::{self, File};
use std::io::Write;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use tokio::net::TcpStream;
use tokio::sync::oneshot;
use tokio_rustls::TlsConnector;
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

fn create_file(path: &Path, size: usize) {
    let mut f = File::create(path).unwrap();
    let pat: Vec<u8> = (0..64 * 1024).map(|i| (i % 251) as u8).collect();
    let mut rem = size;
    while rem > 0 {
        let n = rem.min(pat.len());
        f.write_all(&pat[..n]).unwrap();
        rem -= n;
    }
    f.sync_all().unwrap();
}

async fn run_multipath_case(
    size: usize,
    chunk_size: usize,
    paths: Vec<MultipathWorkerSpec>,
) -> nexfuse_transfer::multipath::MultipathSendReport {
    let src_dir = TempDirGuard::new("nexfuse_mp_src");
    let dst_dir = TempDirGuard::new("nexfuse_mp_dst");
    let src_file = src_dir.path().join("payload.bin");
    create_file(&src_file, size);
    let (expected_size, expected_hash) = hash_file_streaming(&src_file).unwrap();

    let (ready_tx, ready_rx) = oneshot::channel::<(SocketAddr, String)>();
    let dst_path = dst_dir.path().to_path_buf();
    let recv_task = tokio::spawn(async move {
        receive_multipath(
            MultipathReceiveOptions {
                bind_addr: "127.0.0.1:0".parse().unwrap(),
                dest_dir: dst_path,
                device_name: "mp-recv".into(),
                overwrite: true,
                safety_margin: DEFAULT_STORAGE_SAFETY_MARGIN,
                subject_alt_names: vec!["localhost".into(), "127.0.0.1".into()],
                journal_path: None,
                resume: false,
            },
            |addr, fp| {
                let _ = ready_tx.send((addr, fp));
            },
            |_offer| true,
        )
        .await
    });

    let (addr, fp) = ready_rx.await.unwrap();
    let send_report = send_multipath(MultipathSendOptions {
        target_addr: addr,
        server_name: "127.0.0.1".into(),
        expected_fingerprint: fp,
        file_path: src_file,
        device_name: "mp-send".into(),
        chunk_size,
        policy: SchedulingPolicy::TailAware,
        paths,
        transfer_id: None,
    })
    .await
    .unwrap();

    let recv_report = recv_task.await.unwrap().unwrap();
    assert_eq!(send_report.bytes_sent, expected_size);
    assert_eq!(recv_report.bytes_received, expected_size);
    assert_eq!(recv_report.verified_blake3, expected_hash);
    assert_eq!(
        hash_file_streaming(&recv_report.output_path).unwrap().1,
        expected_hash
    );
    send_report
}

#[tokio::test]
async fn multipath_single_two_three_four_paths() {
    let mb = 1024 * 1024;
    for count in [1usize, 2, 3, 4] {
        let paths: Vec<_> = (0..count)
            .map(|i| MultipathWorkerSpec {
                path_id: format!("loop-{i}"),
                bind_ip: Some("127.0.0.1".parse().unwrap()),
                interface_index: None,
                target_addr: None,
                throttle_bps: None,
                latency_ms: 0,
                fail_after_chunks: None,
            })
            .collect();
        let report = run_multipath_case(12 * mb, mb, paths).await;
        let total_chunks: u64 = report.per_path.iter().map(|m| m.chunks_completed).sum();
        assert_eq!(total_chunks, 12);
    }
}

#[tokio::test]
async fn multipath_throttled_unequal_paths_and_failover() {
    let mb = 1024 * 1024;
    let paths = vec![
        MultipathWorkerSpec {
            path_id: "fast-sim".into(),
            bind_ip: Some("127.0.0.1".parse().unwrap()),
            interface_index: None,
            target_addr: None,
            throttle_bps: Some(16.0 * mb as f64),
            latency_ms: 0,
            fail_after_chunks: Some(2), // simulate mid-transfer drop!
        },
        MultipathWorkerSpec {
            path_id: "backup-sim".into(),
            bind_ip: Some("127.0.0.1".parse().unwrap()),
            interface_index: None,
            target_addr: None,
            throttle_bps: Some(12.0 * mb as f64),
            latency_ms: 5,
            fail_after_chunks: None,
        },
    ];
    let report = run_multipath_case(8 * mb, mb, paths).await;
    let total_chunks: u64 = report.per_path.iter().map(|m| m.chunks_completed).sum();
    assert_eq!(total_chunks, 8);
}

#[tokio::test]
async fn multipath_rejects_unauthorized_path_join() {
    let src_dir = TempDirGuard::new("nexfuse_mp_auth_src");
    let dst_dir = TempDirGuard::new("nexfuse_mp_auth_dst");
    let src_file = src_dir.path().join("x.bin");
    create_file(&src_file, 1024);

    let (ready_tx, ready_rx) = oneshot::channel::<(SocketAddr, String)>();
    let dst_path = dst_dir.path().to_path_buf();
    let recv_task = tokio::spawn(async move {
        receive_multipath(
            MultipathReceiveOptions {
                bind_addr: "127.0.0.1:0".parse().unwrap(),
                dest_dir: dst_path,
                device_name: "mp-recv".into(),
                overwrite: true,
                safety_margin: DEFAULT_STORAGE_SAFETY_MARGIN,
                subject_alt_names: vec!["localhost".into(), "127.0.0.1".into()],
                journal_path: None,
                resume: false,
            },
            |addr, fp| {
                let _ = ready_tx.send((addr, fp));
            },
            |_offer| true,
        )
        .await
    });

    let (addr, fp) = ready_rx.await.unwrap();
    let tls = build_pinned_client_config(&fp).unwrap();
    let conn = TlsConnector::from(tls);
    let sn = ServerName::try_from("127.0.0.1".to_string()).unwrap();

    // Open control channel and approve offer.
    let mut ctrl = conn
        .connect(sn.clone(), TcpStream::connect(addr).await.unwrap())
        .await
        .unwrap();
    write_json_frame(
        &mut ctrl,
        &ControlMessage::Hello {
            protocol_version: PROTOCOL_VERSION,
            device_name: "s".into(),
        },
    )
    .await
    .unwrap();
    let _ = read_json_frame::<_, ControlMessage>(&mut ctrl)
        .await
        .unwrap();
    let (_, hash) = hash_file_streaming(&src_file).unwrap();
    write_json_frame(
        &mut ctrl,
        &ControlMessage::Offer {
            transfer_id: "tid1".into(),
            file_name: "x.bin".into(),
            size_bytes: 1024,
            chunk_size: 1024,
            chunk_count: 1,
            expected_blake3: hash,
        },
    )
    .await
    .unwrap();
    let accept = read_json_frame::<_, ControlMessage>(&mut ctrl)
        .await
        .unwrap();
    let sid = match accept {
        ControlMessage::Accept {
            session_id: Some(s),
            ..
        } => s,
        other => panic!("unexpected: {other:?}"),
    };

    // Attempt rogue PATH_JOIN with wrong session token.
    let mut rogue = conn
        .connect(sn, TcpStream::connect(addr).await.unwrap())
        .await
        .unwrap();
    write_json_frame(
        &mut rogue,
        &ControlMessage::PathJoin {
            transfer_id: "tid1".into(),
            session_id: sid,
            path_id: "rogue".into(),
            session_token: "wrong-token".into(),
            nonce: "0123456789abcdef0123".into(),
            timestamp_ms: 1,
        },
    )
    .await
    .unwrap();
    let reply = read_json_frame::<_, ControlMessage>(&mut rogue)
        .await
        .unwrap();
    assert!(matches!(reply, ControlMessage::Reject { .. }));
    recv_task.abort();
}
