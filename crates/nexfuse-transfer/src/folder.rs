//! Production multipath recursive folder transfer engine over pinned `rustls` TLS.
//!
//! Combines `scan_tree_into_journal`, `SmallFileBatch` (`<= 64 KiB` / `<= 1 MiB`),
//! `DrrWorkQueue` (byte-based Deficit Round Robin), `MultipathWorkerSpec` (`--path-map` +
//! `create_bound_tcp_socket` with zero silent fallback), `ReplayGuard`, durable flush-before-commit
//! in `TransferJournal`, and per-file BLAKE3 verification — NO ZIP staging.

use crate::multipath::MultipathWorkerSpec;
use crate::tls::{build_pinned_client_config, generate_server_tls_config};
use nexfuse_core::session::{constant_time_eq, new_nonce, new_session_token, ReplayGuard};
use nexfuse_core::{
    blake3_hex, read_json_frame, write_json_frame, NexFuseError, DEFAULT_CHUNK_SIZE,
    GLOBAL_PAYLOAD_BUFFER_BUDGET, MAX_BATCH_PAYLOAD, PROTOCOL_VERSION, SMALL_FILE_THRESHOLD,
};
use nexfuse_network::{create_bound_tcp_socket, InterfaceMetrics};
use nexfuse_storage::journal::{TransferJournal, TransferLifecycleState};
use nexfuse_storage::manifest::scan_tree_into_journal;
use nexfuse_storage::{
    available_space_bytes, check_capacity, ensure_destination_dir, hash_file_streaming,
    validate_relative_path,
};
use nexfuse_turbo::scheduler::{DrrWorkQueue, WorkClass, WorkItem};
use rustls::pki_types::ServerName;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Mutex;
use tokio_rustls::{TlsAcceptor, TlsConnector};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "SCREAMING_SNAKE_CASE")]
enum FolderMsg {
    Hello {
        protocol_version: u16,
    },
    Offer {
        transfer_id: String,
        root_name: String,
        total_files: u64,
        total_dirs: u64,
        total_bytes: u64,
        total_work_items: u64,
        manifest_blake3: String,
    },
    Accept {
        transfer_id: String,
        session_id: String,
        session_token: String,
    },
    Reject {
        reason: String,
    },
    PathJoin {
        transfer_id: String,
        session_id: String,
        path_id: String,
        session_token: String,
        nonce: String,
    },
    PathJoined {
        path_id: String,
    },
    DirBatch {
        paths: Vec<String>,
    },
    SmallBatch {
        batch_id: u64,
        records: Vec<SmallRecordWire>,
    },
    LargeChunkHeader {
        relative_path: String,
        file_size: u64,
        total_file_chunks: u64,
        expected_file_blake3: String,
        chunk_index: u64,
        offset: u64,
        length: usize,
        chunk_blake3: String,
    },
    Ack {
        duplicate: bool,
    },
    Goodbye,
    Complete {
        files_received: u64,
        dirs_created: u64,
        bytes_received: u64,
        batches_received: u64,
        duplicates_ignored: u64,
    },
    Error {
        message: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct SmallRecordWire {
    relative_path: String,
    blake3_hex: String,
    payload: Vec<u8>,
}

/// Work item scheduled across concurrent path workers via `DrrWorkQueue`.
#[derive(Debug, Clone)]
enum FolderWorkItem {
    SmallBatch {
        batch_id: u64,
        files: Vec<String>,
    },
    LargeChunk {
        relative_path: String,
        file_size: u64,
        total_file_chunks: u64,
        expected_file_blake3: String,
        chunk_index: u64,
        offset: u64,
        length: usize,
    },
}

/// Metadata shown to the receiver before accepting a recursive folder transfer.
#[derive(Debug, Clone)]
pub struct FolderOffer {
    pub transfer_id: String,
    pub root_name: String,
    pub total_files: u64,
    pub total_dirs: u64,
    pub total_bytes: u64,
    pub available_bytes: u64,
}

/// Options for receiving a complete recursive directory tree.
pub struct FolderReceiveOptions {
    pub bind_addr: SocketAddr,
    pub dest_dir: PathBuf,
    pub journal_path: PathBuf,
    pub safety_margin: u64,
    pub subject_alt_names: Vec<String>,
}

/// Options for sending a complete recursive directory tree across 1..N authenticated paths.
pub struct FolderSendOptions {
    pub target_addr: SocketAddr,
    pub server_name: String,
    pub expected_fingerprint: String,
    pub source_dir: PathBuf,
    pub journal_path: PathBuf,
    pub chunk_size: usize,
    /// Optional explicit worker paths (`--path-map` / `--bind-path`). Empty = 1 default path.
    pub paths: Vec<MultipathWorkerSpec>,
}

/// Summary returned after a folder transfer completes.
#[derive(Debug, Clone)]
pub struct FolderTransferReport {
    pub transfer_id: String,
    pub output_root: PathBuf,
    pub files: u64,
    pub dirs: u64,
    pub bytes: u64,
    pub small_batches: u64,
    pub duplicates_ignored: u64,
    pub drr_small_dispatched: u64,
    pub drr_large_dispatched: u64,
    pub manifest_scan_ms: u64,
    pub elapsed_secs: f64,
    pub per_path: Vec<InterfaceMetrics>,
}

struct ReceiverLargeFileState {
    entry_id: i64,
    part_path: PathBuf,
    total_chunks: u64,
    completed_chunks: HashSet<u64>,
    published: bool,
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn safe_join(root: &Path, relative_posix: &str) -> Result<PathBuf, NexFuseError> {
    validate_relative_path(relative_posix)?;
    let mut out = root.to_path_buf();
    for part in relative_posix.split('/') {
        if !part.is_empty() {
            out.push(part);
        }
    }
    Ok(out)
}

/// Starts a multipath TLS folder receiver.
/// Control channel accepts `OFFER`, performs storage preflight & explicit approval, then accepts
/// concurrent `PATH_JOIN` streams carrying `SmallBatch` and `LargeChunk` payloads.
pub async fn receive_folder<R, A>(
    opts: FolderReceiveOptions,
    on_ready: R,
    approve: A,
) -> Result<FolderTransferReport, NexFuseError>
where
    R: FnOnce(SocketAddr, String),
    A: FnOnce(&FolderOffer) -> bool,
{
    let dest_root = ensure_destination_dir(&opts.dest_dir)?;
    let (tls_cfg, fp) = generate_server_tls_config(opts.subject_alt_names)?;
    let acceptor = TlsAcceptor::from(tls_cfg);
    let listener = TcpListener::bind(opts.bind_addr).await?;
    on_ready(listener.local_addr()?, fp);

    // 1. Control connection
    let (ctrl_tcp, _) = listener.accept().await?;
    let mut ctrl = acceptor
        .accept(ctrl_tcp)
        .await
        .map_err(|e| NexFuseError::Tls(format!("folder tls accept: {e}")))?;

    match read_json_frame::<_, FolderMsg>(&mut ctrl).await? {
        FolderMsg::Hello { protocol_version } if protocol_version == PROTOCOL_VERSION => {}
        other => {
            return Err(NexFuseError::Protocol(format!(
                "expected folder HELLO, got {other:?}"
            )));
        }
    }
    write_json_frame(
        &mut ctrl,
        &FolderMsg::Hello {
            protocol_version: PROTOCOL_VERSION,
        },
    )
    .await?;

    let (
        transfer_id,
        root_name,
        total_files,
        total_dirs,
        total_bytes,
        total_work_items,
        manifest_blake3,
    ) = match read_json_frame::<_, FolderMsg>(&mut ctrl).await? {
        FolderMsg::Offer {
            transfer_id,
            root_name,
            total_files,
            total_dirs,
            total_bytes,
            total_work_items,
            manifest_blake3,
        } => (
            transfer_id,
            root_name,
            total_files,
            total_dirs,
            total_bytes,
            total_work_items,
            manifest_blake3,
        ),
        other => {
            return Err(NexFuseError::Protocol(format!(
                "expected folder OFFER, got {other:?}"
            )));
        }
    };

    validate_relative_path(&root_name)?;
    let available = available_space_bytes(&dest_root)?;
    if let Err(err) = check_capacity(total_bytes, opts.safety_margin, available) {
        let _ = write_json_frame(
            &mut ctrl,
            &FolderMsg::Reject {
                reason: err.to_string(),
            },
        )
        .await;
        return Err(err);
    }

    let offer = FolderOffer {
        transfer_id: transfer_id.clone(),
        root_name: root_name.clone(),
        total_files,
        total_dirs,
        total_bytes,
        available_bytes: available,
    };
    if !approve(&offer) {
        let _ = write_json_frame(
            &mut ctrl,
            &FolderMsg::Reject {
                reason: "rejected by receiver".into(),
            },
        )
        .await;
        return Err(NexFuseError::Rejected("rejected by receiver".into()));
    }

    let out_root = dest_root.join(&root_name);
    fs::create_dir_all(&out_root)?;
    let session_id = Uuid::new_v4().to_string();
    let session_token = new_session_token();

    let journal = TransferJournal::open(&opts.journal_path)?;
    journal.upsert_transfer(
        &transfer_id,
        "folder-sender",
        "recv",
        TransferLifecycleState::Transferring.as_str(),
        &manifest_blake3,
        Some(&out_root.to_string_lossy()),
        now_ms(),
    )?;

    write_json_frame(
        &mut ctrl,
        &FolderMsg::Accept {
            transfer_id: transfer_id.clone(),
            session_id: session_id.clone(),
            session_token: session_token.clone(),
        },
    )
    .await?;

    let start = Instant::now();
    let mut dirs_created: u64 = 0;

    // 2. Receive all directory batches on control stream first (preserves empty dirs cleanly).
    loop {
        match read_json_frame::<_, FolderMsg>(&mut ctrl).await? {
            FolderMsg::DirBatch { paths } => {
                for rel in paths {
                    let target = safe_join(&out_root, &rel)?;
                    fs::create_dir_all(&target)?;
                    dirs_created += 1;
                }
                write_json_frame(&mut ctrl, &FolderMsg::Ack { duplicate: false }).await?;
            }
            FolderMsg::Ack { .. } => break, // Sentinel meaning "all directories sent"
            other => {
                return Err(NexFuseError::Protocol(format!(
                    "expected DirBatch or sentinel Ack, got {other:?}"
                )));
            }
        }
    }

    // 3. Shared receiver state across concurrent PATH_JOIN data streams.
    let journal = Arc::new(Mutex::new(journal));
    let replay_guard = Arc::new(Mutex::new(ReplayGuard::new(4096)));
    let large_files = Arc::new(Mutex::new(HashMap::<String, ReceiverLargeFileState>::new()));
    let done_batches = Arc::new(Mutex::new(HashSet::<u64>::new()));
    let counts = Arc::new(Mutex::new((0u64, 0u64, 0u64, 0u64, 0u64))); // (work_done, files, bytes, batches, dups)
    let (done_tx, mut done_rx) = tokio::sync::watch::channel(total_work_items == 0);
    let mut worker_handles = Vec::new();

    while !*done_rx.borrow() {
        tokio::select! {
            _ = done_rx.changed() => {
                if *done_rx.borrow() {
                    break;
                }
            }
            accepted = listener.accept() => {
                let (tcp, _) = accepted?;
                let acceptor_c = acceptor.clone();
                let tid = transfer_id.clone();
                let sid = session_id.clone();
                let tok = session_token.clone();
                let rg = Arc::clone(&replay_guard);
                let out_c = out_root.clone();
                let j_c = Arc::clone(&journal);
                let lf_c = Arc::clone(&large_files);
                let db_c = Arc::clone(&done_batches);
                let cnt_c = Arc::clone(&counts);
                let dtx = done_tx.clone();

                worker_handles.push(tokio::spawn(async move {
                    let Ok(mut stream) = acceptor_c.accept(tcp).await else { return; };
                    let Ok(FolderMsg::PathJoin {
                        transfer_id: jtid,
                        session_id: jsid,
                        path_id,
                        session_token: jtok,
                        nonce,
                    }) = read_json_frame::<_, FolderMsg>(&mut stream).await else {
                        return;
                    };
                    if jtid != tid
                        || jsid != sid
                        || !constant_time_eq(jtok.as_bytes(), tok.as_bytes())
                        || rg.lock().await.check_and_record(&nonce).is_err()
                    {
                        let _ = write_json_frame(&mut stream, &FolderMsg::Reject { reason: "unauthorized PATH_JOIN".into() }).await;
                        return;
                    }
                    if write_json_frame(&mut stream, &FolderMsg::PathJoined { path_id }).await.is_err() {
                        return;
                    }

                    let mut chunk_buf = vec![0u8; DEFAULT_CHUNK_SIZE];
                    loop {
                        let msg = match read_json_frame::<_, FolderMsg>(&mut stream).await {
                            Ok(m) => m,
                            Err(_) => break,
                        };
                        match msg {
                            FolderMsg::SmallBatch { batch_id, records } => {
                                let dup = {
                                    let mut set = db_c.lock().await;
                                    !set.insert(batch_id)
                                };
                                if dup {
                                    cnt_c.lock().await.4 += 1;
                                    if write_json_frame(&mut stream, &FolderMsg::Ack { duplicate: true }).await.is_err() { break; }
                                    continue;
                                }
                                let mut batch_bytes = 0u64;
                                let mut batch_files = 0u64;
                                let mut receipts = Vec::with_capacity(records.len());
                                let mut ok = true;
                                for rec in records {
                                    if blake3_hex(&rec.payload) != rec.blake3_hex {
                                        ok = false;
                                        break;
                                    }
                                    let Ok(target) = safe_join(&out_c, &rec.relative_path) else {
                                        ok = false;
                                        break;
                                    };
                                    if let Some(parent) = target.parent() {
                                        if fs::create_dir_all(parent).is_err() { ok = false; break; }
                                    }
                                    let Ok(mut f) = File::create(&target) else { ok = false; break; };
                                    if f.write_all(&rec.payload).is_err() || f.sync_data().is_err() { ok = false; break; }
                                    batch_bytes += rec.payload.len() as u64;
                                    batch_files += 1;
                                    receipts.push((rec.relative_path, rec.payload.len() as u64, rec.blake3_hex));
                                }
                                if !ok {
                                    let _ = write_json_frame(&mut stream, &FolderMsg::Error { message: "small batch write/hash failed".into() }).await;
                                    break;
                                }
                                {
                                    let mut j = j_c.lock().await;
                                    for (rel, sz, h) in &receipts {
                                        if let Ok(eid) = j.upsert_file(
                                            &tid, rel, "file", *sz, DEFAULT_CHUNK_SIZE, u64::from(*sz > 0), Some(h.as_str()), None
                                        ) {
                                            let _ = j.commit_durable_chunk_batch(eid, &[(0, h.as_str(), 1)]);
                                        }
                                    }
                                }
                                let done_now = {
                                    let mut c = cnt_c.lock().await;
                                    c.0 += 1;
                                    c.1 += batch_files;
                                    c.2 += batch_bytes;
                                    c.3 += 1;
                                    c.0 >= total_work_items
                                };
                                if write_json_frame(&mut stream, &FolderMsg::Ack { duplicate: false }).await.is_err() { break; }
                                if done_now {
                                    let _ = dtx.send(true);
                                    break;
                                }
                            }
                            FolderMsg::LargeChunkHeader {
                                relative_path,
                                file_size,
                                total_file_chunks,
                                expected_file_blake3,
                                chunk_index,
                                offset,
                                length,
                                chunk_blake3,
                            } => {
                                if length == 0 || length > DEFAULT_CHUNK_SIZE { break; }
                                let payload = &mut chunk_buf[..length];
                                if stream.read_exact(payload).await.is_err() { break; }
                                if blake3_hex(payload) != chunk_blake3 {
                                    let _ = write_json_frame(&mut stream, &FolderMsg::Error { message: "chunk hash mismatch".into() }).await;
                                    continue;
                                }
                                let Ok(final_path) = safe_join(&out_c, &relative_path) else { break; };
                                let part_path = final_path.with_extension("nexfuse.part");
                                if let Some(parent) = final_path.parent() {
                                    let _ = fs::create_dir_all(parent);
                                }

                                let (entry_id, is_dup, should_publish) = {
                                    let mut map = lf_c.lock().await;
                                    if !map.contains_key(&relative_path) {
                                        let eid = j_c.lock().await.upsert_file(
                                            &tid, &relative_path, "file", file_size, DEFAULT_CHUNK_SIZE,
                                            total_file_chunks, Some(&expected_file_blake3), None
                                        ).unwrap_or(0);
                                        let _ = j_c.lock().await.set_file_staging_path(eid, &part_path.to_string_lossy());
                                        map.insert(relative_path.clone(), ReceiverLargeFileState {
                                            entry_id: eid,
                                            part_path: part_path.clone(),
                                            total_chunks: total_file_chunks,
                                            completed_chunks: HashSet::new(),
                                            published: false,
                                        });
                                    }
                                    let st = map.get_mut(&relative_path).unwrap();
                                    if st.completed_chunks.contains(&chunk_index) {
                                        (st.entry_id, true, false)
                                    } else {
                                        let Ok(mut f) = OpenOptions::new().create(true).truncate(false).read(true).write(true).open(&st.part_path) else { break; };
                                        if f.seek(SeekFrom::Start(offset)).is_err() || f.write_all(payload).is_err() || f.sync_data().is_err() {
                                            break;
                                        }
                                        st.completed_chunks.insert(chunk_index);
                                        let ready = !st.published && st.completed_chunks.len() as u64 == st.total_chunks;
                                        if ready {
                                            st.published = true;
                                        }
                                        (st.entry_id, false, ready)
                                    }
                                };

                                if is_dup {
                                    cnt_c.lock().await.4 += 1;
                                    if write_json_frame(&mut stream, &FolderMsg::Ack { duplicate: true }).await.is_err() { break; }
                                    continue;
                                }

                                let _ = j_c.lock().await.commit_durable_chunk_batch(entry_id, &[(chunk_index, chunk_blake3.as_str(), 1)]);

                                if should_publish {
                                    let Ok((actual_sz, actual_hash)) = hash_file_streaming(&part_path) else { break; };
                                    if actual_sz != file_size || actual_hash != expected_file_blake3 {
                                        let _ = fs::remove_file(&part_path);
                                        let _ = write_json_frame(&mut stream, &FolderMsg::Error { message: "final large file hash mismatch".into() }).await;
                                        break;
                                    }
                                    if final_path.exists() { let _ = fs::remove_file(&final_path); }
                                    if fs::rename(&part_path, &final_path).is_err() { break; }
                                }

                                let done_now = {
                                    let mut c = cnt_c.lock().await;
                                    c.0 += 1;
                                    if should_publish { c.1 += 1; }
                                    c.2 += length as u64;
                                    c.0 >= total_work_items
                                };
                                if write_json_frame(&mut stream, &FolderMsg::Ack { duplicate: false }).await.is_err() { break; }
                                if done_now {
                                    let _ = dtx.send(true);
                                    break;
                                }
                            }
                            FolderMsg::Goodbye => break,
                            _ => break,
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

    let (_, files_received, bytes_received, batches_received, duplicates_ignored) =
        *counts.lock().await;
    {
        let j = journal.lock().await;
        j.transition_state(&transfer_id, TransferLifecycleState::Verifying, now_ms())?;
        j.transition_state(&transfer_id, TransferLifecycleState::Completed, now_ms())?;
    }

    write_json_frame(
        &mut ctrl,
        &FolderMsg::Complete {
            files_received,
            dirs_created,
            bytes_received,
            batches_received,
            duplicates_ignored,
        },
    )
    .await?;

    Ok(FolderTransferReport {
        transfer_id,
        output_root: out_root,
        files: files_received,
        dirs: dirs_created,
        bytes: bytes_received,
        small_batches: batches_received,
        duplicates_ignored,
        drr_small_dispatched: 0,
        drr_large_dispatched: 0,
        manifest_scan_ms: 0,
        elapsed_secs: start.elapsed().as_secs_f64(),
        per_path: Vec::new(),
    })
}

/// Scans `opts.source_dir` into SQLite, exchanges manifest offer & creates directories, then
/// dispatches `SmallFileBatch` and `4 MiB` large-file chunks across 1..N authenticated `PATH_JOIN`
/// workers using a shared byte-based `DrrWorkQueue` and `64 MiB` global buffer budget.
pub async fn send_folder(opts: FolderSendOptions) -> Result<FolderTransferReport, NexFuseError> {
    if !opts.source_dir.is_dir() {
        return Err(NexFuseError::InvalidPath(format!(
            "source is not a directory: {}",
            opts.source_dir.display()
        )));
    }
    let root_name = opts
        .source_dir
        .file_name()
        .ok_or_else(|| NexFuseError::InvalidPath("source directory missing name".into()))?
        .to_string_lossy()
        .to_string();
    validate_relative_path(&root_name)?;

    let worker_specs = if opts.paths.is_empty() {
        vec![MultipathWorkerSpec {
            path_id: "folder-path-0".into(),
            bind_ip: None,
            interface_index: None,
            target_addr: None,
            throttle_bps: None,
            latency_ms: 0,
            fail_after_chunks: None,
        }]
    } else {
        opts.paths
    };

    let transfer_id = Uuid::new_v4().to_string();
    let journal = TransferJournal::open(&opts.journal_path)?;
    journal.upsert_transfer(
        &transfer_id,
        "folder-receiver",
        "send",
        TransferLifecycleState::Scanning.as_str(),
        "pending",
        None,
        now_ms(),
    )?;
    let scan = scan_tree_into_journal(&opts.source_dir, &transfer_id, opts.chunk_size, &journal)?;

    // Build paged manifest & DRR work queue.
    let mut manifest_hasher = blake3::Hasher::new();
    let mut dirs = Vec::new();
    let mut queue: DrrWorkQueue<FolderWorkItem> =
        DrrWorkQueue::new(MAX_BATCH_PAYLOAD, opts.chunk_size);
    let mut small_accum: Vec<String> = Vec::new();
    let mut small_bytes: usize = 0;
    let mut next_batch_id: u64 = 1;
    let mut total_work_items: u64 = 0;

    let mut offset = 0i64;
    loop {
        let page = journal.load_manifest_page(&transfer_id, offset, 1000)?;
        if page.is_empty() {
            break;
        }
        offset += page.len() as i64;
        for row in page {
            manifest_hasher.update(row.relative_path.as_bytes());
            manifest_hasher.update(&row.size_bytes.to_le_bytes());
            if row.entry_type == "directory" {
                dirs.push(row.relative_path);
            } else if row.size_bytes <= SMALL_FILE_THRESHOLD as u64 {
                let sz = row.size_bytes as usize;
                if !small_accum.is_empty()
                    && (small_bytes + sz > MAX_BATCH_PAYLOAD || small_accum.len() >= 256)
                {
                    queue.push(WorkItem {
                        class: WorkClass::SmallBatch,
                        byte_cost: small_bytes.max(1),
                        payload: FolderWorkItem::SmallBatch {
                            batch_id: next_batch_id,
                            files: std::mem::take(&mut small_accum),
                        },
                    });
                    next_batch_id += 1;
                    small_bytes = 0;
                    total_work_items += 1;
                }
                small_accum.push(row.relative_path);
                small_bytes += sz;
            } else {
                let full_path = safe_join(&opts.source_dir, &row.relative_path)?;
                let (sz, exp_hash) = hash_file_streaming(&full_path)?;
                let num_chunks = sz.div_ceil(opts.chunk_size as u64);
                for cidx in 0..num_chunks {
                    let off = cidx * opts.chunk_size as u64;
                    let len = (sz - off).min(opts.chunk_size as u64) as usize;
                    queue.push(WorkItem {
                        class: WorkClass::LargeChunk,
                        byte_cost: len,
                        payload: FolderWorkItem::LargeChunk {
                            relative_path: row.relative_path.clone(),
                            file_size: sz,
                            total_file_chunks: num_chunks,
                            expected_file_blake3: exp_hash.clone(),
                            chunk_index: cidx,
                            offset: off,
                            length: len,
                        },
                    });
                    total_work_items += 1;
                }
            }
        }
    }
    if !small_accum.is_empty() {
        queue.push(WorkItem {
            class: WorkClass::SmallBatch,
            byte_cost: small_bytes.max(1),
            payload: FolderWorkItem::SmallBatch {
                batch_id: next_batch_id,
                files: small_accum,
            },
        });
        total_work_items += 1;
    }

    let manifest_blake3 = manifest_hasher.finalize().to_hex().to_string();
    journal.upsert_transfer(
        &transfer_id,
        "folder-receiver",
        "send",
        TransferLifecycleState::AwaitingApproval.as_str(),
        &manifest_blake3,
        None,
        now_ms(),
    )?;

    let tls_cfg = build_pinned_client_config(&opts.expected_fingerprint)?;
    let connector = TlsConnector::from(tls_cfg);
    let sn = ServerName::try_from(opts.server_name.clone())
        .map_err(|_| NexFuseError::Tls("invalid server name".into()))?;
    let mut ctrl = connector
        .connect(sn.clone(), TcpStream::connect(opts.target_addr).await?)
        .await
        .map_err(|e| NexFuseError::Tls(format!("folder tls connect: {e}")))?;

    write_json_frame(
        &mut ctrl,
        &FolderMsg::Hello {
            protocol_version: PROTOCOL_VERSION,
        },
    )
    .await?;
    let _ = read_json_frame::<_, FolderMsg>(&mut ctrl).await?;

    write_json_frame(
        &mut ctrl,
        &FolderMsg::Offer {
            transfer_id: transfer_id.clone(),
            root_name,
            total_files: scan.files,
            total_dirs: scan.directories,
            total_bytes: scan.total_bytes,
            total_work_items,
            manifest_blake3,
        },
    )
    .await?;

    let (session_id, session_token) = match read_json_frame::<_, FolderMsg>(&mut ctrl).await? {
        FolderMsg::Accept {
            session_id,
            session_token,
            ..
        } => (session_id, session_token),
        FolderMsg::Reject { reason } => return Err(NexFuseError::Rejected(reason)),
        other => {
            return Err(NexFuseError::Protocol(format!(
                "expected Accept, got {other:?}"
            )));
        }
    };
    journal.transition_state(&transfer_id, TransferLifecycleState::Transferring, now_ms())?;
    let start = Instant::now();

    // Send directories on control channel, then sentinel Ack.
    for chunk in dirs.chunks(250) {
        write_json_frame(
            &mut ctrl,
            &FolderMsg::DirBatch {
                paths: chunk.to_vec(),
            },
        )
        .await?;
        let _ = read_json_frame::<_, FolderMsg>(&mut ctrl).await?;
    }
    write_json_frame(&mut ctrl, &FolderMsg::Ack { duplicate: false }).await?;

    // Dispatch shared DRR queue across concurrent authenticated PATH_JOIN workers.
    let shared_q = Arc::new(Mutex::new(queue));
    let in_flight_budget = Arc::new(tokio::sync::Semaphore::new(GLOBAL_PAYLOAD_BUFFER_BUDGET));
    let mut handles = Vec::new();

    for spec in worker_specs {
        let conn_c = connector.clone();
        let sn_c = sn.clone();
        let default_target = opts.target_addr;
        let target = spec.target_addr.unwrap_or(default_target);
        let tid = transfer_id.clone();
        let sid = session_id.clone();
        let tok = session_token.clone();
        let src_c = opts.source_dir.clone();
        let q_c = Arc::clone(&shared_q);
        let budget_c = Arc::clone(&in_flight_budget);

        handles.push(tokio::spawn(async move {
            let w_start = Instant::now();
            let mut metrics = InterfaceMetrics {
                path_id: spec.path_id.clone(),
                interface_index: spec.interface_index,
                ..Default::default()
            };
            let tcp_res = match spec.bind_ip {
                Some(ip) => match create_bound_tcp_socket(ip, spec.interface_index) {
                    Ok(sock) => {
                        let ts = tokio::net::TcpSocket::from_std_stream(sock.into());
                        ts.connect(target).await
                    }
                    Err(e) => Err(std::io::Error::other(e.to_string())),
                },
                None => TcpStream::connect(target).await,
            };
            let Ok(tcp) = tcp_res else {
                metrics.failures += 1;
                return metrics;
            };
            metrics.local_addr = tcp.local_addr().ok().map(|a| a.to_string());
            metrics.remote_addr = tcp.peer_addr().ok().map(|a| a.to_string());

            let sn_for_path = spec
                .target_addr
                .and_then(|a| ServerName::try_from(a.ip().to_string()).ok())
                .unwrap_or(sn_c);
            let Ok(mut stream) = conn_c.connect(sn_for_path, tcp).await else {
                metrics.failures += 1;
                return metrics;
            };
            if write_json_frame(
                &mut stream,
                &FolderMsg::PathJoin {
                    transfer_id: tid,
                    session_id: sid,
                    path_id: spec.path_id.clone(),
                    session_token: tok,
                    nonce: new_nonce(),
                },
            )
            .await
            .is_err()
            {
                metrics.failures += 1;
                return metrics;
            }
            if !matches!(
                read_json_frame::<_, FolderMsg>(&mut stream).await,
                Ok(FolderMsg::PathJoined { .. })
            ) {
                metrics.failures += 1;
                return metrics;
            }

            let mut buf = vec![0u8; opts.chunk_size];
            loop {
                let maybe_item = q_c.lock().await.pop_next();
                let Some(item) = maybe_item else {
                    break;
                };
                let cost = item.byte_cost.min(GLOBAL_PAYLOAD_BUFFER_BUDGET) as u32;
                let Ok(_permit) = budget_c.clone().acquire_many_owned(cost).await else {
                    q_c.lock().await.push_front(item);
                    break;
                };
                match item.payload.clone() {
                    FolderWorkItem::SmallBatch { batch_id, files } => {
                        let mut records = Vec::with_capacity(files.len());
                        let mut batch_bytes = 0u64;
                        let mut ok = true;
                        for rel in files {
                            let Ok(fp) = safe_join(&src_c, &rel) else {
                                ok = false;
                                break;
                            };
                            let Ok(data) = fs::read(&fp) else {
                                ok = false;
                                break;
                            };
                            batch_bytes += data.len() as u64;
                            records.push(SmallRecordWire {
                                relative_path: rel,
                                blake3_hex: blake3_hex(&data),
                                payload: data,
                            });
                        }
                        if !ok
                            || write_json_frame(
                                &mut stream,
                                &FolderMsg::SmallBatch { batch_id, records },
                            )
                            .await
                            .is_err()
                            || !matches!(
                                read_json_frame::<_, FolderMsg>(&mut stream).await,
                                Ok(FolderMsg::Ack { .. })
                            )
                        {
                            q_c.lock().await.push_front(item);
                            metrics.failures += 1;
                            break;
                        }
                        metrics.chunks_completed += 1;
                        metrics.bytes_transferred += batch_bytes;
                    }
                    FolderWorkItem::LargeChunk {
                        relative_path,
                        file_size,
                        total_file_chunks,
                        expected_file_blake3,
                        chunk_index,
                        offset,
                        length,
                    } => {
                        let Ok(fp) = safe_join(&src_c, &relative_path) else {
                            metrics.failures += 1;
                            break;
                        };
                        let Ok(mut f) = File::open(&fp) else {
                            q_c.lock().await.push_front(item);
                            metrics.failures += 1;
                            break;
                        };
                        if f.seek(SeekFrom::Start(offset)).is_err()
                            || f.read_exact(&mut buf[..length]).is_err()
                        {
                            q_c.lock().await.push_front(item);
                            metrics.failures += 1;
                            break;
                        }
                        let ch = blake3_hex(&buf[..length]);
                        if write_json_frame(
                            &mut stream,
                            &FolderMsg::LargeChunkHeader {
                                relative_path,
                                file_size,
                                total_file_chunks,
                                expected_file_blake3,
                                chunk_index,
                                offset,
                                length,
                                chunk_blake3: ch,
                            },
                        )
                        .await
                        .is_err()
                            || stream.write_all(&buf[..length]).await.is_err()
                            || stream.flush().await.is_err()
                            || !matches!(
                                read_json_frame::<_, FolderMsg>(&mut stream).await,
                                Ok(FolderMsg::Ack { .. })
                            )
                        {
                            q_c.lock().await.push_front(item);
                            metrics.failures += 1;
                            break;
                        }
                        metrics.chunks_completed += 1;
                        metrics.bytes_transferred += length as u64;
                    }
                }
            }
            let _ = write_json_frame(&mut stream, &FolderMsg::Goodbye).await;
            metrics.elapsed_ms = w_start.elapsed().as_millis() as u64;
            metrics
        }));
    }

    let mut per_path = Vec::new();
    for h in handles {
        if let Ok(m) = h.await {
            per_path.push(m);
        }
    }

    let (drr_small, drr_large) = {
        let q = shared_q.lock().await;
        (q.small_dispatched, q.large_dispatched)
    };

    let FolderMsg::Complete {
        files_received,
        dirs_created,
        bytes_received,
        batches_received,
        duplicates_ignored,
    } = read_json_frame::<_, FolderMsg>(&mut ctrl).await?
    else {
        return Err(NexFuseError::Protocol("expected folder Complete".into()));
    };

    journal.transition_state(&transfer_id, TransferLifecycleState::Verifying, now_ms())?;
    journal.transition_state(&transfer_id, TransferLifecycleState::Completed, now_ms())?;

    Ok(FolderTransferReport {
        transfer_id,
        output_root: opts.source_dir,
        files: files_received,
        dirs: dirs_created,
        bytes: bytes_received,
        small_batches: batches_received,
        duplicates_ignored,
        drr_small_dispatched: drr_small,
        drr_large_dispatched: drr_large,
        manifest_scan_ms: scan.elapsed_ms,
        elapsed_secs: start.elapsed().as_secs_f64(),
        per_path,
    })
}
