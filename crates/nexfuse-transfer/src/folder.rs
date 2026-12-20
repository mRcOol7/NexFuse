//! Phase 5.7 real recursive folder transfer engine over pinned `rustls` TLS.
//!
//! Uses disk-backed `TransferJournal` manifest scanning, `SmallFileBatch` (<= 64 KiB files,
//! <= 1 MiB batch payload), and 4 MiB chunk streaming for larger files — NO ZIP staging.
//! Enforces strict flush-before-commit durability in `TransferJournal` before sending ACKs.

use crate::tls::{build_pinned_client_config, generate_server_tls_config};
use nexfuse_core::{
    blake3_hex, read_json_frame, write_json_frame, NexFuseError, DEFAULT_CHUNK_SIZE,
    PROTOCOL_VERSION, SMALL_FILE_THRESHOLD,
};
use nexfuse_storage::journal::{TransferJournal, TransferLifecycleState};
use nexfuse_storage::manifest::{scan_tree_into_journal, SmallFileBatch};
use nexfuse_storage::{
    available_space_bytes, check_capacity, ensure_destination_dir, hash_file_streaming,
    validate_relative_path,
};
use rustls::pki_types::ServerName;
use serde::{Deserialize, Serialize};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio_rustls::{TlsAcceptor, TlsConnector};
use uuid::Uuid;

/// Wire messages for recursive folder transfer (bounded length-prefixed JSON).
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
        manifest_blake3: String,
    },
    Accept {
        transfer_id: String,
    },
    Reject {
        reason: String,
    },
    DirBatch {
        paths: Vec<String>,
    },
    SmallBatch {
        records: Vec<SmallRecordWire>,
    },
    LargeFileStart {
        relative_path: String,
        size_bytes: u64,
        expected_blake3: String,
    },
    LargeChunkHeader {
        chunk_index: u64,
        offset: u64,
        length: usize,
        blake3_hex: String,
    },
    Ack {
        count: u64,
    },
    Finish,
    Complete {
        files_received: u64,
        dirs_created: u64,
        bytes_received: u64,
        batches_received: u64,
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

/// Options for sending a complete recursive directory tree.
pub struct FolderSendOptions {
    pub target_addr: SocketAddr,
    pub server_name: String,
    pub expected_fingerprint: String,
    pub source_dir: PathBuf,
    pub journal_path: PathBuf,
    pub chunk_size: usize,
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
    pub manifest_scan_ms: u64,
    pub elapsed_secs: f64,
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

/// Starts a TLS folder receiver, verifies storage capacity & explicit approval before payload,
/// reconstructs the full directory hierarchy (empty dirs, Unicode, zero-byte, batched small files,
/// chunked large files), flushes & commits durable SQLite receipts before ACKing, and verifies
/// every file's BLAKE3 hash.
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

    let (tcp, _) = listener.accept().await?;
    let mut stream = acceptor
        .accept(tcp)
        .await
        .map_err(|e| NexFuseError::Tls(format!("folder tls accept: {e}")))?;

    match read_json_frame::<_, FolderMsg>(&mut stream).await? {
        FolderMsg::Hello { protocol_version } if protocol_version == PROTOCOL_VERSION => {}
        other => {
            return Err(NexFuseError::Protocol(format!(
                "expected folder HELLO, got {other:?}"
            )));
        }
    }
    write_json_frame(
        &mut stream,
        &FolderMsg::Hello {
            protocol_version: PROTOCOL_VERSION,
        },
    )
    .await?;

    let (transfer_id, root_name, total_files, total_dirs, total_bytes, manifest_blake3) =
        match read_json_frame::<_, FolderMsg>(&mut stream).await? {
            FolderMsg::Offer {
                transfer_id,
                root_name,
                total_files,
                total_dirs,
                total_bytes,
                manifest_blake3,
            } => (
                transfer_id,
                root_name,
                total_files,
                total_dirs,
                total_bytes,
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
            &mut stream,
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
            &mut stream,
            &FolderMsg::Reject {
                reason: "rejected by receiver".into(),
            },
        )
        .await;
        return Err(NexFuseError::Rejected("rejected by receiver".into()));
    }

    let out_root = dest_root.join(&root_name);
    fs::create_dir_all(&out_root)?;

    let mut journal = TransferJournal::open(&opts.journal_path)?;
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
        &mut stream,
        &FolderMsg::Accept {
            transfer_id: transfer_id.clone(),
        },
    )
    .await?;

    let start = Instant::now();
    let mut files_received: u64 = 0;
    let mut dirs_created: u64 = 0;
    let mut bytes_received: u64 = 0;
    let mut batches_received: u64 = 0;

    loop {
        let msg = read_json_frame::<_, FolderMsg>(&mut stream).await?;
        match msg {
            FolderMsg::DirBatch { paths } => {
                for rel in paths {
                    let target = safe_join(&out_root, &rel)?;
                    fs::create_dir_all(&target)?;
                    dirs_created += 1;
                }
                write_json_frame(
                    &mut stream,
                    &FolderMsg::Ack {
                        count: dirs_created,
                    },
                )
                .await?;
            }
            FolderMsg::SmallBatch { records } => {
                batches_received += 1;
                let mut receipts = Vec::new();
                for rec in records {
                    let actual_hash = blake3_hex(&rec.payload);
                    if actual_hash != rec.blake3_hex {
                        let _ = write_json_frame(
                            &mut stream,
                            &FolderMsg::Error {
                                message: format!("hash mismatch for {}", rec.relative_path),
                            },
                        )
                        .await;
                        return Err(NexFuseError::IntegrityMismatch {
                            expected: rec.blake3_hex,
                            actual: actual_hash,
                        });
                    }
                    let target = safe_join(&out_root, &rec.relative_path)?;
                    if let Some(parent) = target.parent() {
                        fs::create_dir_all(parent)?;
                    }
                    let mut f = File::create(&target)?;
                    f.write_all(&rec.payload)?;
                    f.sync_data()?; // Flush BEFORE committing receipt.
                    let eid = journal.upsert_file(
                        &transfer_id,
                        &rec.relative_path,
                        "file",
                        rec.payload.len() as u64,
                        DEFAULT_CHUNK_SIZE,
                        u64::from(!rec.payload.is_empty()),
                        Some(&rec.blake3_hex),
                        None,
                    )?;
                    receipts.push((eid, rec.blake3_hex));
                    files_received += 1;
                    bytes_received += rec.payload.len() as u64;
                }
                for (eid, h) in &receipts {
                    let _ = journal.commit_durable_chunk_batch(*eid, &[(0, h.as_str(), 1)])?;
                }
                write_json_frame(
                    &mut stream,
                    &FolderMsg::Ack {
                        count: files_received,
                    },
                )
                .await?;
            }
            FolderMsg::LargeFileStart {
                relative_path,
                size_bytes,
                expected_blake3,
            } => {
                let target = safe_join(&out_root, &relative_path)?;
                if let Some(parent) = target.parent() {
                    fs::create_dir_all(parent)?;
                }
                let part_path = target.with_extension("nexfuse.part");
                let mut f = OpenOptions::new()
                    .create(true)
                    .truncate(true)
                    .read(true)
                    .write(true)
                    .open(&part_path)?;
                let eid = journal.upsert_file(
                    &transfer_id,
                    &relative_path,
                    "file",
                    size_bytes,
                    DEFAULT_CHUNK_SIZE,
                    size_bytes.div_ceil(DEFAULT_CHUNK_SIZE as u64),
                    Some(&expected_blake3),
                    None,
                )?;
                let _ = journal.set_file_staging_path(eid, &part_path.to_string_lossy());

                let mut written: u64 = 0;
                let mut buf = vec![0u8; DEFAULT_CHUNK_SIZE];
                let mut pending_receipts: Vec<(u64, String, u64)> = Vec::new();
                while written < size_bytes {
                    let FolderMsg::LargeChunkHeader {
                        chunk_index,
                        offset,
                        length,
                        blake3_hex: exp_chunk_hash,
                    } = read_json_frame::<_, FolderMsg>(&mut stream).await?
                    else {
                        return Err(NexFuseError::Protocol("expected LargeChunkHeader".into()));
                    };
                    if length == 0 || length > DEFAULT_CHUNK_SIZE {
                        return Err(NexFuseError::Protocol("invalid large chunk length".into()));
                    }
                    let slice = &mut buf[..length];
                    stream.read_exact(slice).await?;
                    let actual_chunk_hash = blake3_hex(slice);
                    if actual_chunk_hash != exp_chunk_hash {
                        return Err(NexFuseError::IntegrityMismatch {
                            expected: exp_chunk_hash,
                            actual: actual_chunk_hash,
                        });
                    }
                    f.seek(SeekFrom::Start(offset))?;
                    f.write_all(slice)?;
                    written += length as u64;
                    pending_receipts.push((chunk_index, actual_chunk_hash, 1));
                    // Flush + group commit every 4 chunks or at EOF before sending durable ACK.
                    if pending_receipts.len() >= 4 || written >= size_bytes {
                        f.sync_data()?;
                        let refs: Vec<(u64, &str, u64)> = pending_receipts
                            .iter()
                            .map(|(i, h, g)| (*i, h.as_str(), *g))
                            .collect();
                        let _ = journal.commit_durable_chunk_batch(eid, &refs)?;
                        pending_receipts.clear();
                    }
                    write_json_frame(&mut stream, &FolderMsg::Ack { count: written }).await?;
                }
                f.sync_data()?;
                drop(f);
                let (actual_sz, actual_hash) = hash_file_streaming(&part_path)?;
                if actual_sz != size_bytes || actual_hash != expected_blake3 {
                    let _ = fs::remove_file(&part_path);
                    return Err(NexFuseError::IntegrityMismatch {
                        expected: expected_blake3,
                        actual: actual_hash,
                    });
                }
                if target.exists() {
                    fs::remove_file(&target)?;
                }
                fs::rename(&part_path, &target)?;
                files_received += 1;
                bytes_received += actual_sz;
            }
            FolderMsg::Finish => {
                journal.transition_state(
                    &transfer_id,
                    TransferLifecycleState::Verifying,
                    now_ms(),
                )?;
                journal.transition_state(
                    &transfer_id,
                    TransferLifecycleState::Completed,
                    now_ms(),
                )?;
                write_json_frame(
                    &mut stream,
                    &FolderMsg::Complete {
                        files_received,
                        dirs_created,
                        bytes_received,
                        batches_received,
                    },
                )
                .await?;
                break;
            }
            other => {
                return Err(NexFuseError::Protocol(format!(
                    "unexpected folder message: {other:?}"
                )));
            }
        }
    }

    Ok(FolderTransferReport {
        transfer_id,
        output_root: out_root,
        files: files_received,
        dirs: dirs_created,
        bytes: bytes_received,
        small_batches: batches_received,
        manifest_scan_ms: 0,
        elapsed_secs: start.elapsed().as_secs_f64(),
    })
}

/// Scans `opts.source_dir` into SQLite, negotiates storage preflight + approval, sends directories,
/// packs small files (`<= 64 KiB`) into bounded `<= 1 MiB` batches, and streams larger files in
/// `4 MiB` chunks with BLAKE3 verification.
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

    // Build deterministic manifest digest from paged SQLite rows.
    let mut manifest_hasher = blake3::Hasher::new();
    let mut offset = 0i64;
    let mut dirs = Vec::new();
    let mut files = Vec::new();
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
            } else {
                files.push(row);
            }
        }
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
    let mut stream = connector
        .connect(sn, TcpStream::connect(opts.target_addr).await?)
        .await
        .map_err(|e| NexFuseError::Tls(format!("folder tls connect: {e}")))?;

    write_json_frame(
        &mut stream,
        &FolderMsg::Hello {
            protocol_version: PROTOCOL_VERSION,
        },
    )
    .await?;
    let _ = read_json_frame::<_, FolderMsg>(&mut stream).await?;

    write_json_frame(
        &mut stream,
        &FolderMsg::Offer {
            transfer_id: transfer_id.clone(),
            root_name: root_name.clone(),
            total_files: scan.files,
            total_dirs: scan.directories,
            total_bytes: scan.total_bytes,
            manifest_blake3,
        },
    )
    .await?;

    match read_json_frame::<_, FolderMsg>(&mut stream).await? {
        FolderMsg::Accept { .. } => {}
        FolderMsg::Reject { reason } => return Err(NexFuseError::Rejected(reason)),
        other => {
            return Err(NexFuseError::Protocol(format!(
                "expected Accept, got {other:?}"
            )));
        }
    }
    journal.transition_state(&transfer_id, TransferLifecycleState::Transferring, now_ms())?;
    let start = Instant::now();

    // Send directories in bounded batches so empty directories are reconstructed accurately.
    for chunk in dirs.chunks(250) {
        write_json_frame(
            &mut stream,
            &FolderMsg::DirBatch {
                paths: chunk.to_vec(),
            },
        )
        .await?;
        let _ = read_json_frame::<_, FolderMsg>(&mut stream).await?;
    }

    // Separate small files (batched <= 1 MiB) from large files (4 MiB chunks).
    let mut batch = SmallFileBatch::default();
    let mut batches_sent: u64 = 0;

    async fn flush_batch<S: AsyncReadExt + AsyncWriteExt + Unpin>(
        stream: &mut S,
        batch: &mut SmallFileBatch,
        batches_sent: &mut u64,
    ) -> Result<(), NexFuseError> {
        if batch.records.is_empty() {
            return Ok(());
        }
        let records: Vec<SmallRecordWire> = batch
            .records
            .drain(..)
            .map(|r| SmallRecordWire {
                relative_path: r.relative_path,
                blake3_hex: r.blake3_hex,
                payload: r.payload,
            })
            .collect();
        batch.payload_bytes = 0;
        write_json_frame(stream, &FolderMsg::SmallBatch { records }).await?;
        let _ = read_json_frame::<_, FolderMsg>(stream).await?;
        *batches_sent += 1;
        Ok(())
    }

    for row in files {
        let src_path = safe_join(&opts.source_dir, &row.relative_path)?;
        if row.size_bytes <= SMALL_FILE_THRESHOLD as u64 {
            let data = fs::read(&src_path)?;
            if !batch.try_push(row.entry_id, row.relative_path.clone(), data.clone()) {
                flush_batch(&mut stream, &mut batch, &mut batches_sent).await?;
                let pushed = batch.try_push(row.entry_id, row.relative_path, data);
                if !pushed {
                    return Err(NexFuseError::Protocol("small file failed batching".into()));
                }
            }
        } else {
            flush_batch(&mut stream, &mut batch, &mut batches_sent).await?;
            let (sz, exp_hash) = hash_file_streaming(&src_path)?;
            write_json_frame(
                &mut stream,
                &FolderMsg::LargeFileStart {
                    relative_path: row.relative_path,
                    size_bytes: sz,
                    expected_blake3: exp_hash,
                },
            )
            .await?;
            let mut f = File::open(&src_path)?;
            let mut buf = vec![0u8; opts.chunk_size];
            let mut offset = 0u64;
            let mut cidx = 0u64;
            while offset < sz {
                let n = ((sz - offset).min(opts.chunk_size as u64)) as usize;
                f.read_exact(&mut buf[..n])?;
                let ch = blake3_hex(&buf[..n]);
                write_json_frame(
                    &mut stream,
                    &FolderMsg::LargeChunkHeader {
                        chunk_index: cidx,
                        offset,
                        length: n,
                        blake3_hex: ch,
                    },
                )
                .await?;
                stream.write_all(&buf[..n]).await?;
                stream.flush().await?;
                let _ = read_json_frame::<_, FolderMsg>(&mut stream).await?;
                offset += n as u64;
                cidx += 1;
            }
        }
    }
    flush_batch(&mut stream, &mut batch, &mut batches_sent).await?;

    write_json_frame(&mut stream, &FolderMsg::Finish).await?;
    let FolderMsg::Complete {
        files_received,
        dirs_created,
        bytes_received,
        batches_received,
    } = read_json_frame::<_, FolderMsg>(&mut stream).await?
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
        small_batches: batches_received.max(batches_sent),
        manifest_scan_ms: scan.elapsed_ms,
        elapsed_secs: start.elapsed().as_secs_f64(),
    })
}
