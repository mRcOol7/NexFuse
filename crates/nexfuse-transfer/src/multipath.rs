//! Multipath TLS transfer engine using one control session + N authenticated `PATH_JOIN` data paths.
//! Supports optional durable SQLite (`TransferJournal`) flush-before-commit receipts, real process
//! kill-and-resume negotiation (`missing_chunks`), live pause/cancel polling, and ENOSPC safe pause.
//!
//! NOTE: Localhost multi-socket runs are **simulated** multipath tests — physical bandwidth
//! aggregation requires two reachable devices and independent OS network interfaces.

use crate::single_path::TransferOffer;
use crate::tls::{build_pinned_client_config, generate_server_tls_config};
use nexfuse_core::session::{constant_time_eq, new_nonce, new_session_token, ReplayGuard};
use nexfuse_core::{
    blake3_hex, chunk_count, read_json_frame, write_json_frame, ChunkHeader, ControlMessage,
    NexFuseError, DEFAULT_CHUNK_SIZE, PROTOCOL_VERSION,
};
use nexfuse_network::{create_bound_tcp_socket, InterfaceMetrics};
use nexfuse_storage::journal::{TransferJournal, TransferLifecycleState};
use nexfuse_storage::{
    available_space_bytes, check_capacity, ensure_destination_dir, hash_file_streaming,
    validate_relative_path, StagingFile,
};
use nexfuse_turbo::scheduler::{ChunkScheduler, PathState, SchedulingPolicy};
use rustls::pki_types::ServerName;
use std::collections::HashSet;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Mutex;
use tokio_rustls::{TlsAcceptor, TlsConnector};
use uuid::Uuid;

/// Configuration for one multipath receiver session.
pub struct MultipathReceiveOptions {
    pub bind_addr: SocketAddr,
    pub dest_dir: PathBuf,
    pub device_name: String,
    pub overwrite: bool,
    pub safety_margin: u64,
    pub subject_alt_names: Vec<String>,
    /// Optional durable SQLite journal enabling live pause/cancel and crash recovery.
    pub journal_path: Option<PathBuf>,
    /// When `true` (and `journal_path` is set), reconciles existing `.nexfuse.part` + receipts.
    pub resume: bool,
}

/// Summary returned when the multipath receiver finishes.
#[derive(Debug, Clone)]
pub struct MultipathReceiveReport {
    pub transfer_id: String,
    pub session_id: String,
    pub output_path: PathBuf,
    pub bytes_received: u64,
    pub reused_bytes: u64,
    pub verified_blake3: String,
    pub unique_chunks: u64,
    pub duplicate_chunks_ignored: u64,
    pub elapsed_secs: f64,
}

/// One sender worker path specification.
#[derive(Debug, Clone)]
pub struct MultipathWorkerSpec {
    pub path_id: String,
    /// Optional explicit source IP to bind (IPv4 or IPv6). Never silently falls back on error.
    pub bind_ip: Option<IpAddr>,
    /// Optional explicit OS interface index for `IP_UNICAST_IF` / `IPV6_UNICAST_IF`.
    pub interface_index: Option<u32>,
    /// Optional per-path destination endpoint (e.g. Wi-Fi `192.168.1.36:45870`, Eth `192.168.10.2:45870`).
    pub target_addr: Option<SocketAddr>,
    /// Optional application-level test throttle (bytes/sec). `None` = unthrottled.
    pub throttle_bps: Option<f64>,
    /// Optional artificial latency per chunk (ms) for simulated tests.
    pub latency_ms: u64,
    /// Optional fault injection: drop path after completing N chunks (for failover tests).
    pub fail_after_chunks: Option<u64>,
}

/// Configuration for one multipath sender session.
pub struct MultipathSendOptions {
    pub target_addr: SocketAddr,
    pub server_name: String,
    pub expected_fingerprint: String,
    pub file_path: PathBuf,
    pub device_name: String,
    pub chunk_size: usize,
    pub policy: SchedulingPolicy,
    pub paths: Vec<MultipathWorkerSpec>,
    /// Optional stable transfer ID (used to resume an interrupted transfer).
    pub transfer_id: Option<String>,
}

/// Summary returned when the multipath sender finishes.
#[derive(Debug, Clone)]
pub struct MultipathSendReport {
    pub transfer_id: String,
    pub session_id: String,
    pub bytes_sent: u64,
    pub reused_bytes: u64,
    pub retransmitted_bytes: u64,
    pub expected_blake3: String,
    pub verified_blake3: String,
    pub elapsed_secs: f64,
    pub per_path: Vec<InterfaceMetrics>,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Starts a multipath TLS receiver that accepts one control channel, approves the offer,
/// authenticates any number of `PATH_JOIN` data streams with replay protection, writes unique
/// chunks by checked offset, optionally commits durable `TransferJournal` receipts after
/// `sync_data()`, supports live pause/cancel polling, verifies final BLAKE3, and publishes.
pub async fn receive_multipath<R, A>(
    opts: MultipathReceiveOptions,
    on_ready: R,
    approve: A,
) -> Result<MultipathReceiveReport, NexFuseError>
where
    R: FnOnce(SocketAddr, String),
    A: FnOnce(&TransferOffer) -> bool,
{
    let dest_dir = ensure_destination_dir(&opts.dest_dir)?;
    let (tls_config, fingerprint) = generate_server_tls_config(opts.subject_alt_names)?;
    let acceptor = TlsAcceptor::from(tls_config);
    let listener = TcpListener::bind(opts.bind_addr).await?;
    let local_addr = listener.local_addr()?;
    on_ready(local_addr, fingerprint);

    // Control connection
    let (ctrl_tcp, _) = listener.accept().await?;
    let mut ctrl = acceptor
        .accept(ctrl_tcp)
        .await
        .map_err(|e| NexFuseError::Tls(format!("control tls accept: {e}")))?;

    let peer_name = match read_json_frame::<_, ControlMessage>(&mut ctrl).await? {
        ControlMessage::Hello {
            protocol_version,
            device_name,
        } => {
            if protocol_version != PROTOCOL_VERSION {
                return Err(NexFuseError::Protocol(format!(
                    "unsupported protocol version {protocol_version}"
                )));
            }
            device_name
        }
        other => {
            return Err(NexFuseError::Protocol(format!(
                "expected HELLO, got {other:?}"
            )));
        }
    };

    write_json_frame(
        &mut ctrl,
        &ControlMessage::Hello {
            protocol_version: PROTOCOL_VERSION,
            device_name: opts.device_name,
        },
    )
    .await?;

    let (transfer_id, file_name, size_bytes, chunk_size, total_chunks, expected_blake3) =
        match read_json_frame::<_, ControlMessage>(&mut ctrl).await? {
            ControlMessage::Offer {
                transfer_id,
                file_name,
                size_bytes,
                chunk_size,
                chunk_count: offered,
                expected_blake3,
            } => (
                transfer_id,
                file_name,
                size_bytes,
                chunk_size,
                offered,
                expected_blake3,
            ),
            other => {
                return Err(NexFuseError::Protocol(format!(
                    "expected OFFER, got {other:?}"
                )));
            }
        };

    if chunk_size == 0 || chunk_size > DEFAULT_CHUNK_SIZE {
        return Err(NexFuseError::Protocol(format!(
            "invalid chunk_size {chunk_size}"
        )));
    }
    if chunk_count(size_bytes, chunk_size)? != total_chunks {
        return Err(NexFuseError::Protocol("chunk_count mismatch".into()));
    }
    validate_relative_path(&file_name)?;
    let available = available_space_bytes(&dest_dir)?;
    let resume_mode = opts.resume && opts.journal_path.is_some();
    if !resume_mode {
        check_capacity(size_bytes, opts.safety_margin, available)?;
    }

    let offer = TransferOffer {
        transfer_id: transfer_id.clone(),
        peer_name,
        file_name: file_name.clone(),
        size_bytes,
        available_bytes: available,
        expected_blake3: expected_blake3.clone(),
    };
    if !approve(&offer) {
        let _ = write_json_frame(
            &mut ctrl,
            &ControlMessage::Reject {
                transfer_id,
                reason: "rejected by receiver".into(),
            },
        )
        .await;
        return Err(NexFuseError::Rejected("rejected by receiver".into()));
    }

    let session_id = Uuid::new_v4().to_string();
    let session_token = new_session_token();

    // Open staging file (resuming existing .nexfuse.part when journal + resume enabled).
    let (staging_raw, _existed) = if opts.journal_path.is_some() {
        StagingFile::open_for_resume(
            &dest_dir,
            &file_name,
            &transfer_id,
            size_bytes,
            opts.overwrite,
        )?
    } else {
        (
            StagingFile::create(
                &dest_dir,
                &file_name,
                &transfer_id,
                size_bytes,
                opts.overwrite,
            )?,
            false,
        )
    };
    let part_path = staging_raw.part_path().to_path_buf();

    // Open optional durable SQLite journal & reconcile previously durable chunks.
    let mut initial_completed = HashSet::<u64>::new();
    let mut missing_chunks_opt: Option<Vec<u64>> = None;
    let mut entry_id_opt: Option<i64> = None;
    let journal_opt: Option<Arc<Mutex<TransferJournal>>> =
        if let Some(ref jpath) = opts.journal_path {
            let j = TransferJournal::open(jpath)?;
            if !opts.resume {
                j.upsert_transfer(
                    &transfer_id,
                    "multipath-sender",
                    "recv",
                    TransferLifecycleState::Transferring.as_str(),
                    &expected_blake3,
                    Some(&dest_dir.to_string_lossy()),
                    now_ms() as i64,
                )?;
            } else {
                j.validate_manifest_hash(&transfer_id, &expected_blake3)?;
            }
            let eid = j.upsert_file(
                &transfer_id,
                &file_name,
                "file",
                size_bytes,
                chunk_size,
                total_chunks,
                Some(&expected_blake3),
                None,
            )?;
            entry_id_opt = Some(eid);
            if opts.resume {
                let rec = j.reconcile_entry(eid, total_chunks, Some(&part_path))?;
                initial_completed = rec.durable_chunks;
                missing_chunks_opt = Some(rec.missing_chunks);
                j.set_transfer_state(
                    &transfer_id,
                    TransferLifecycleState::Transferring.as_str(),
                    now_ms() as i64,
                )?;
            }
            j.set_file_staging_path(eid, &part_path.to_string_lossy())?;
            j.upsert_recovery_metadata(
                &transfer_id,
                Some(&part_path.to_string_lossy()),
                Some(&dest_dir.to_string_lossy()),
                now_ms() as i64,
                false,
            )?;
            Some(Arc::new(Mutex::new(j)))
        } else {
            None
        };

    let reused_bytes: u64 = initial_completed
        .iter()
        .map(|&idx| {
            let off = idx * chunk_size as u64;
            size_bytes.saturating_sub(off).min(chunk_size as u64)
        })
        .sum();

    let staging = Arc::new(Mutex::new(staging_raw));
    let completed = Arc::new(Mutex::new(initial_completed));
    let duplicates = Arc::new(Mutex::new(0u64));
    let replay_guard = Arc::new(Mutex::new(ReplayGuard::new(4096)));

    let already_complete = completed.lock().await.len() as u64 == total_chunks;
    write_json_frame(
        &mut ctrl,
        &ControlMessage::Accept {
            transfer_id: transfer_id.clone(),
            session_id: Some(session_id.clone()),
            session_token: Some(session_token.clone()),
            missing_chunks: missing_chunks_opt,
        },
    )
    .await?;

    let start = Instant::now();
    let (done_tx, mut done_rx) = tokio::sync::watch::channel(already_complete);
    let mut aborted_reason: Option<String> = None;
    let mut worker_handles = Vec::new();

    while !*done_rx.borrow() {
        // Live pause / cancel control check against TransferJournal.
        if let Some(ref j_arc) = journal_opt {
            if let Ok(Some(st)) = j_arc.lock().await.get_transfer_state(&transfer_id) {
                if st == "Paused" || st == "Cancelled" {
                    aborted_reason = Some(st);
                    break;
                }
            }
        }

        tokio::select! {
            _ = done_rx.changed() => {
                if *done_rx.borrow() {
                    break;
                }
            }
            _ = tokio::time::sleep(Duration::from_millis(200)) => {
                // Periodic loop wakeup for live pause/cancel polling.
            }
            accepted = listener.accept() => {
                let (tcp, _) = accepted?;
                let acceptor_c = acceptor.clone();
                let tid = transfer_id.clone();
                let sid = session_id.clone();
                let tok = session_token.clone();
                let rg = Arc::clone(&replay_guard);
                let stg = Arc::clone(&staging);
                let comp = Arc::clone(&completed);
                let dups = Arc::clone(&duplicates);
                let j_c = journal_opt.clone();
                let dtx = done_tx.clone();
                let dest_c = dest_dir.clone();

                worker_handles.push(tokio::spawn(async move {
                    let Ok(mut stream) = acceptor_c.accept(tcp).await else {
                        return;
                    };
                    let Ok(ControlMessage::PathJoin {
                        transfer_id: jtid,
                        session_id: jsid,
                        path_id,
                        session_token: jtok,
                        nonce,
                        timestamp_ms: _,
                    }) = read_json_frame::<_, ControlMessage>(&mut stream).await
                    else {
                        let _ = write_json_frame(
                            &mut stream,
                            &ControlMessage::Error {
                                code: "INVALID_PATH_JOIN".into(),
                                message: "expected PATH_JOIN".into(),
                            },
                        ).await;
                        return;
                    };

                    if jtid != tid || jsid != sid || !constant_time_eq(jtok.as_bytes(), tok.as_bytes()) {
                        let _ = write_json_frame(
                            &mut stream,
                            &ControlMessage::Reject {
                                transfer_id: tid,
                                reason: "unauthorized PATH_JOIN".into(),
                            },
                        ).await;
                        return;
                    }
                    if rg.lock().await.check_and_record(&nonce).is_err() {
                        let _ = write_json_frame(
                            &mut stream,
                            &ControlMessage::Reject {
                                transfer_id: tid,
                                reason: "replayed PATH_JOIN nonce".into(),
                            },
                        ).await;
                        return;
                    }

                    if write_json_frame(
                        &mut stream,
                        &ControlMessage::PathJoined {
                            transfer_id: tid.clone(),
                            session_id: sid.clone(),
                            path_id,
                        },
                    ).await.is_err() {
                        return;
                    }

                    let mut buf = vec![0u8; chunk_size];
                    loop {
                        // Live pause/cancel check before accepting next chunk.
                        if let Some(ref j_arc) = j_c {
                            if let Ok(Some(st)) = j_arc.lock().await.get_transfer_state(&tid) {
                                if st == "Paused" || st == "Cancelled" {
                                    let _ = write_json_frame(
                                        &mut stream,
                                        &ControlMessage::Cancel {
                                            transfer_id: tid.clone(),
                                            reason: format!("live transfer state: {st}"),
                                        },
                                    ).await;
                                    break;
                                }
                            }
                        }

                        let header = match read_json_frame::<_, ChunkHeader>(&mut stream).await {
                            Ok(h) => h,
                            Err(_) => break,
                        };
                        if header.transfer_id != tid
                            || header.length == 0
                            || header.length > chunk_size
                        {
                            break;
                        }
                        let payload = &mut buf[..header.length];
                        if stream.read_exact(payload).await.is_err() {
                            break;
                        }
                        let actual_hash = blake3_hex(payload);
                        if actual_hash != header.blake3_hex {
                            let _ = write_json_frame(
                                &mut stream,
                                &ControlMessage::Error {
                                    code: "CHUNK_INTEGRITY_MISMATCH".into(),
                                    message: format!("chunk {} hash mismatch", header.chunk_index),
                                },
                            ).await;
                            continue;
                        }

                        let (already_done, is_final, write_err) = {
                            let mut set = comp.lock().await;
                            if set.contains(&header.chunk_index) {
                                *dups.lock().await += 1;
                                (true, set.len() as u64 == total_chunks, None)
                            } else {
                                let mut sg = stg.lock().await;
                                if let Err(e) = sg.write_chunk_at(header.offset, payload) {
                                    (false, false, Some(e))
                                } else {
                                    // Flush BEFORE durable SQLite commit.
                                    if j_c.is_some() {
                                        if let Err(e) = sg.sync_data() {
                                            (false, false, Some(e))
                                        } else {
                                            set.insert(header.chunk_index);
                                            (false, set.len() as u64 == total_chunks, None)
                                        }
                                    } else {
                                        set.insert(header.chunk_index);
                                        (false, set.len() as u64 == total_chunks, None)
                                    }
                                }
                            }
                        };

                        if let Some(err) = write_err {
                            if let Some(ref j_arc) = j_c {
                                let j = j_arc.lock().await;
                                let _ = j.record_error(&tid, "STORAGE_WRITE_FAILED", &err.to_string(), now_ms() as i64);
                                let _ = j.set_transfer_state(&tid, "Paused", now_ms() as i64);
                            }
                            let _ = write_json_frame(
                                &mut stream,
                                &ControlMessage::Error {
                                    code: "DISK_FULL_OR_WRITE_ERROR".into(),
                                    message: format!("free={}B err={err}", available_space_bytes(&dest_c).unwrap_or(0)),
                                },
                            ).await;
                            break;
                        }

                        // Commit durable receipt BEFORE sending ACK when journal is enabled.
                        if !already_done {
                            if let (Some(j_arc), Some(eid)) = (&j_c, entry_id_opt) {
                                let _ = j_arc.lock().await.commit_durable_chunk_batch(
                                    eid,
                                    &[(header.chunk_index, actual_hash.as_str(), header.lease_generation)],
                                );
                            }
                        }

                        if write_json_frame(
                            &mut stream,
                            &ControlMessage::Ack {
                                transfer_id: tid.clone(),
                                chunk_index: header.chunk_index,
                                lease_generation: header.lease_generation,
                                duplicate: already_done,
                            },
                        ).await.is_err() {
                            break;
                        }

                        if is_final {
                            let _ = dtx.send(true);
                            break;
                        }
                    }
                }));
            }
        }
    }

    for h in worker_handles {
        h.abort();
        let _ = h.await;
    }

    if let Some(reason) = aborted_reason {
        return Err(NexFuseError::Rejected(format!("transfer {reason}")));
    }

    let stg = Arc::try_unwrap(staging)
        .map_err(|_| NexFuseError::Protocol("staging handle still borrowed".into()))?
        .into_inner();
    let (verified_size, output_path) = stg.verify_and_publish(&expected_blake3)?;
    let unique_chunks = completed.lock().await.len() as u64;
    let duplicate_chunks_ignored = *duplicates.lock().await;

    if let Some(ref j_arc) = journal_opt {
        let j = j_arc.lock().await;
        let _ = j.set_transfer_state(
            &transfer_id,
            TransferLifecycleState::Verifying.as_str(),
            now_ms() as i64,
        );
        let _ = j.set_transfer_state(
            &transfer_id,
            TransferLifecycleState::Completed.as_str(),
            now_ms() as i64,
        );
    }

    write_json_frame(
        &mut ctrl,
        &ControlMessage::Complete {
            transfer_id: transfer_id.clone(),
            verified_blake3: expected_blake3.clone(),
            bytes_received: verified_size,
        },
    )
    .await?;

    Ok(MultipathReceiveReport {
        transfer_id,
        session_id,
        output_path,
        bytes_received: verified_size,
        reused_bytes,
        verified_blake3: expected_blake3,
        unique_chunks,
        duplicate_chunks_ignored,
        elapsed_secs: start.elapsed().as_secs_f64(),
    })
}

/// Sends a file concurrently across `opts.paths` using one approved TLS control session
/// and `PATH_JOIN`-authenticated worker connections driven by `ChunkScheduler`.
pub async fn send_multipath(
    opts: MultipathSendOptions,
) -> Result<MultipathSendReport, NexFuseError> {
    if opts.paths.is_empty() {
        return Err(NexFuseError::Protocol(
            "at least one path must be configured".into(),
        ));
    }
    if opts.chunk_size == 0 || opts.chunk_size > DEFAULT_CHUNK_SIZE {
        return Err(NexFuseError::Protocol(format!(
            "chunk_size must be in 1..={DEFAULT_CHUNK_SIZE}"
        )));
    }
    let file_name = opts
        .file_path
        .file_name()
        .ok_or_else(|| NexFuseError::InvalidPath("source path missing filename".into()))?
        .to_string_lossy()
        .to_string();
    validate_relative_path(&file_name)?;

    let (size_bytes, expected_blake3) = hash_file_streaming(&opts.file_path)?;
    let total_chunks = chunk_count(size_bytes, opts.chunk_size)?;
    let transfer_id = opts
        .transfer_id
        .unwrap_or_else(|| Uuid::new_v4().to_string());

    let tls_config = build_pinned_client_config(&opts.expected_fingerprint)?;
    let connector = TlsConnector::from(tls_config);
    let server_name = ServerName::try_from(opts.server_name.clone())
        .map_err(|_| NexFuseError::Tls(format!("invalid server name: {}", opts.server_name)))?;

    let ctrl_tcp = TcpStream::connect(opts.target_addr).await?;
    let mut ctrl = connector
        .connect(server_name.clone(), ctrl_tcp)
        .await
        .map_err(|e| NexFuseError::Tls(format!("control tls connect: {e}")))?;

    write_json_frame(
        &mut ctrl,
        &ControlMessage::Hello {
            protocol_version: PROTOCOL_VERSION,
            device_name: opts.device_name,
        },
    )
    .await?;
    let _ = read_json_frame::<_, ControlMessage>(&mut ctrl).await?;

    write_json_frame(
        &mut ctrl,
        &ControlMessage::Offer {
            transfer_id: transfer_id.clone(),
            file_name,
            size_bytes,
            chunk_size: opts.chunk_size,
            chunk_count: total_chunks,
            expected_blake3: expected_blake3.clone(),
        },
    )
    .await?;

    let (session_id, session_token, missing_chunks) =
        match read_json_frame::<_, ControlMessage>(&mut ctrl).await? {
            ControlMessage::Accept {
                session_id: Some(sid),
                session_token: Some(tok),
                missing_chunks,
                ..
            } => (sid, tok, missing_chunks),
            ControlMessage::Reject { reason, .. } => return Err(NexFuseError::Rejected(reason)),
            other => {
                return Err(NexFuseError::Protocol(format!(
                    "expected multipath ACCEPT, got {other:?}"
                )));
            }
        };

    let start = Instant::now();
    let sched = Arc::new(Mutex::new(ChunkScheduler::new(
        size_bytes,
        opts.chunk_size,
        opts.policy,
    )));
    let reused_bytes = {
        let mut s = sched.lock().await;
        for p in &opts.paths {
            let init_bps = p.throttle_bps.unwrap_or(100.0 * 1024.0 * 1024.0);
            let mut ps = PathState::new(&p.path_id, init_bps);
            ps.max_in_flight = 1;
            s.register_path(ps);
        }
        if let Some(missing) = missing_chunks {
            let missing_set: HashSet<u64> = missing.into_iter().collect();
            let already_durable: Vec<u64> = (0..total_chunks)
                .filter(|i| !missing_set.contains(i))
                .collect();
            s.mark_already_durable(&already_durable)
        } else {
            0
        }
    };

    let mut handles = Vec::new();
    for spec in opts.paths {
        let connector_c = connector.clone();
        let sname_c = server_name.clone();
        let default_target = opts.target_addr;
        let target = spec.target_addr.unwrap_or(default_target);
        let tid = transfer_id.clone();
        let sid = session_id.clone();
        let tok = session_token.clone();
        let fpath = opts.file_path.clone();
        let sched_c = Arc::clone(&sched);

        handles.push(tokio::spawn(async move {
            let w_start = Instant::now();
            let mut metrics = InterfaceMetrics {
                path_id: spec.path_id.clone(),
                interface_index: spec.interface_index,
                ..Default::default()
            };
            let tcp_res = match spec.bind_ip {
                Some(local_ip) => match create_bound_tcp_socket(local_ip, spec.interface_index) {
                    Ok(std_sock) => {
                        let sock = tokio::net::TcpSocket::from_std_stream(std_sock.into());
                        sock.connect(target).await
                    }
                    Err(e) => Err(std::io::Error::other(e.to_string())),
                },
                None => TcpStream::connect(target).await,
            };
            let Ok(tcp) = tcp_res else {
                sched_c.lock().await.disconnect_path(&spec.path_id);
                metrics.failures += 1;
                return metrics;
            };
            metrics.local_addr = tcp.local_addr().ok().map(|a| a.to_string());
            metrics.remote_addr = tcp.peer_addr().ok().map(|a| a.to_string());

            let server_name_for_path = if let Some(per_path_dst) = spec.target_addr {
                ServerName::try_from(per_path_dst.ip().to_string())
                    .unwrap_or_else(|_| sname_c.clone())
            } else {
                sname_c.clone()
            };
            let Ok(mut stream) = connector_c.connect(server_name_for_path, tcp).await else {
                sched_c.lock().await.disconnect_path(&spec.path_id);
                metrics.failures += 1;
                return metrics;
            };

            let join = ControlMessage::PathJoin {
                transfer_id: tid.clone(),
                session_id: sid.clone(),
                path_id: spec.path_id.clone(),
                session_token: tok,
                nonce: new_nonce(),
                timestamp_ms: now_ms(),
            };
            if write_json_frame(&mut stream, &join).await.is_err() {
                sched_c.lock().await.disconnect_path(&spec.path_id);
                metrics.failures += 1;
                return metrics;
            }
            if !matches!(
                read_json_frame::<_, ControlMessage>(&mut stream).await,
                Ok(ControlMessage::PathJoined { .. })
            ) {
                sched_c.lock().await.disconnect_path(&spec.path_id);
                metrics.failures += 1;
                return metrics;
            }

            let Ok(mut file) = File::open(&fpath) else {
                sched_c.lock().await.disconnect_path(&spec.path_id);
                metrics.failures += 1;
                return metrics;
            };
            let mut buf = vec![0u8; opts.chunk_size];

            loop {
                let lease = {
                    let mut s = sched_c.lock().await;
                    let now = start.elapsed().as_millis() as u64;
                    s.expire_stale_leases(now);
                    if s.completed_count() == s.total_chunks() {
                        break;
                    }
                    s.lease_next(&spec.path_id, now)
                };
                let Some(lease) = lease else {
                    tokio::time::sleep(Duration::from_millis(5)).await;
                    let s = sched_c.lock().await;
                    if s.completed_count() == s.total_chunks() {
                        break;
                    }
                    continue;
                };

                if file.seek(SeekFrom::Start(lease.offset)).is_err()
                    || file.read_exact(&mut buf[..lease.length]).is_err()
                {
                    sched_c
                        .lock()
                        .await
                        .report_failure(lease.chunk_index, lease.generation);
                    metrics.failures += 1;
                    break;
                }

                if let Some(bps) = spec.throttle_bps {
                    if bps > 0.0 {
                        tokio::time::sleep(Duration::from_secs_f64(lease.length as f64 / bps))
                            .await;
                    }
                }
                if spec.latency_ms > 0 {
                    tokio::time::sleep(Duration::from_millis(spec.latency_ms)).await;
                }

                let hash = blake3_hex(&buf[..lease.length]);
                let header = ChunkHeader {
                    transfer_id: tid.clone(),
                    chunk_index: lease.chunk_index,
                    offset: lease.offset,
                    length: lease.length,
                    blake3_hex: hash,
                    path_id: Some(spec.path_id.clone()),
                    lease_generation: lease.generation,
                };
                if write_json_frame(&mut stream, &header).await.is_err()
                    || stream.write_all(&buf[..lease.length]).await.is_err()
                    || stream.flush().await.is_err()
                {
                    sched_c.lock().await.disconnect_path(&spec.path_id);
                    metrics.failures += 1;
                    break;
                }

                match read_json_frame::<_, ControlMessage>(&mut stream).await {
                    Ok(ControlMessage::Ack { chunk_index, .. })
                        if chunk_index == lease.chunk_index =>
                    {
                        sched_c.lock().await.ack_verified(
                            lease.chunk_index,
                            lease.generation,
                            start.elapsed().as_millis() as u64,
                        );
                        metrics.chunks_completed += 1;
                        metrics.bytes_transferred += lease.length as u64;
                        if spec.fail_after_chunks == Some(metrics.chunks_completed) {
                            sched_c.lock().await.disconnect_path(&spec.path_id);
                            break;
                        }
                    }
                    _ => {
                        sched_c
                            .lock()
                            .await
                            .report_failure(lease.chunk_index, lease.generation);
                        metrics.failures += 1;
                        break;
                    }
                }
            }

            let _ = write_json_frame(
                &mut stream,
                &ControlMessage::Goodbye {
                    session_id: sid,
                    path_id: spec.path_id,
                    reason: "done".into(),
                },
            )
            .await;
            metrics.elapsed_ms = w_start.elapsed().as_millis() as u64;
            metrics
        }));
    }

    let mut per_path = Vec::new();
    let mut retransmitted_bytes = 0u64;
    for h in handles {
        if let Ok(m) = h.await {
            retransmitted_bytes += m.bytes_transferred;
            per_path.push(m);
        }
    }

    let done = read_json_frame::<_, ControlMessage>(&mut ctrl).await?;
    match done {
        ControlMessage::Complete {
            verified_blake3,
            bytes_received,
            ..
        } => {
            if verified_blake3 != expected_blake3 || bytes_received != size_bytes {
                return Err(NexFuseError::IntegrityMismatch {
                    expected: expected_blake3,
                    actual: verified_blake3,
                });
            }
            Ok(MultipathSendReport {
                transfer_id,
                session_id,
                bytes_sent: size_bytes,
                reused_bytes,
                retransmitted_bytes,
                expected_blake3,
                verified_blake3,
                elapsed_secs: start.elapsed().as_secs_f64(),
                per_path,
            })
        }
        other => Err(NexFuseError::Protocol(format!(
            "expected COMPLETE, got {other:?}"
        ))),
    }
}
