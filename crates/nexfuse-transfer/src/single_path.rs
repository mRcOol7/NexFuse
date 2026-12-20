//! Phase 1 single-path streaming transfer engine over TCP + pinned `rustls` TLS.

use crate::tls::{build_pinned_client_config, generate_server_tls_config};
use nexfuse_core::{
    blake3_hex, chunk_count, read_json_frame, write_json_frame, ChunkHeader, ControlMessage,
    NexFuseError, DEFAULT_CHUNK_SIZE, DEFAULT_STORAGE_SAFETY_MARGIN, PROTOCOL_VERSION,
};
use nexfuse_storage::{
    available_space_bytes, check_capacity, ensure_destination_dir, hash_file_streaming,
    validate_relative_path, StagingFile,
};
use rustls::pki_types::ServerName;
use std::fs::File;
use std::io::Read;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio_rustls::{TlsAcceptor, TlsConnector};
use uuid::Uuid;

/// Metadata describing an incoming transfer offer shown to the receiver for approval.
#[derive(Debug, Clone)]
pub struct TransferOffer {
    pub transfer_id: String,
    pub peer_name: String,
    pub file_name: String,
    pub size_bytes: u64,
    pub available_bytes: u64,
    pub expected_blake3: String,
}

/// Progress snapshot emitted as chunks are transferred and verified.
#[derive(Debug, Clone)]
pub struct ProgressUpdate {
    pub bytes_done: u64,
    pub total_bytes: u64,
    pub speed_mib_per_sec: f64,
    pub eta_seconds: f64,
}

/// Configuration for a single-transfer receiver session.
pub struct ReceiveOptions {
    pub bind_addr: SocketAddr,
    pub dest_dir: PathBuf,
    pub device_name: String,
    pub overwrite: bool,
    pub safety_margin: u64,
    /// Optional test hook simulating limited free space (compiled only with `--features test-hooks`).
    #[cfg(feature = "test-hooks")]
    pub simulated_available_bytes: Option<u64>,
    pub subject_alt_names: Vec<String>,
}

/// Result returned when the receiver completes a transfer.
#[derive(Debug, Clone)]
pub struct ReceiveReport {
    pub transfer_id: String,
    pub output_path: PathBuf,
    pub bytes_received: u64,
    pub verified_blake3: String,
    pub elapsed_secs: f64,
}

/// Configuration for a single-file sender session.
pub struct SendOptions {
    pub target_addr: SocketAddr,
    pub server_name: String,
    pub expected_fingerprint: String,
    pub file_path: PathBuf,
    pub device_name: String,
    pub chunk_size: usize,
    /// Optional test hook to flip one byte in the given chunk index (compiled only with `--features test-hooks`).
    #[cfg(feature = "test-hooks")]
    pub corrupt_chunk_index: Option<u64>,
}

/// Result returned when the sender finishes a transfer.
#[derive(Debug, Clone)]
pub struct SendReport {
    pub transfer_id: String,
    pub bytes_sent: u64,
    pub expected_blake3: String,
    pub verified_blake3: String,
    pub elapsed_secs: f64,
}

/// Starts a TLS listener, invokes `on_ready(bound_addr, fingerprint)`, waits for one sender,
/// validates storage & path safety, requests explicit receiver approval, verifies chunks and
/// whole-file BLAKE3 digest, and atomically publishes the file.
pub async fn receive_once<R, A, P>(
    opts: ReceiveOptions,
    on_ready: R,
    approve: A,
    mut on_progress: P,
) -> Result<ReceiveReport, NexFuseError>
where
    R: FnOnce(SocketAddr, String),
    A: FnOnce(&TransferOffer) -> bool,
    P: FnMut(ProgressUpdate),
{
    let dest_dir = ensure_destination_dir(&opts.dest_dir)?;
    let (tls_config, fingerprint) = generate_server_tls_config(opts.subject_alt_names)?;
    let acceptor = TlsAcceptor::from(tls_config);
    let listener = TcpListener::bind(opts.bind_addr).await?;
    let local_addr = listener.local_addr()?;
    on_ready(local_addr, fingerprint);

    let (tcp, _peer_addr) = listener.accept().await?;
    let mut stream = acceptor
        .accept(tcp)
        .await
        .map_err(|e| NexFuseError::Tls(format!("server tls accept: {e}")))?;

    // 1. Exchange HELLO.
    let peer_hello: ControlMessage = read_json_frame(&mut stream).await?;
    let peer_name = match peer_hello {
        ControlMessage::Hello {
            protocol_version,
            device_name,
        } => {
            if protocol_version != PROTOCOL_VERSION {
                let _ = write_json_frame(
                    &mut stream,
                    &ControlMessage::Error {
                        code: "VERSION_MISMATCH".into(),
                        message: format!(
                            "unsupported protocol version {protocol_version}, expected {PROTOCOL_VERSION}"
                        ),
                    },
                )
                .await;
                return Err(NexFuseError::Protocol(format!(
                    "unsupported protocol version: {protocol_version}"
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
        &mut stream,
        &ControlMessage::Hello {
            protocol_version: PROTOCOL_VERSION,
            device_name: opts.device_name,
        },
    )
    .await?;

    // 2. Receive OFFER & validate path + storage capacity.
    let offer_msg: ControlMessage = read_json_frame(&mut stream).await?;
    let (transfer_id, file_name, size_bytes, chunk_size, expected_chunks, expected_blake3) =
        match offer_msg {
            ControlMessage::Offer {
                transfer_id,
                file_name,
                size_bytes,
                chunk_size,
                chunk_count: offered_chunks,
                expected_blake3,
            } => (
                transfer_id,
                file_name,
                size_bytes,
                chunk_size,
                offered_chunks,
                expected_blake3,
            ),
            other => {
                return Err(NexFuseError::Protocol(format!(
                    "expected OFFER, got {other:?}"
                )));
            }
        };

    if chunk_size == 0 || chunk_size > DEFAULT_CHUNK_SIZE {
        let _ = write_json_frame(
            &mut stream,
            &ControlMessage::Reject {
                transfer_id: transfer_id.clone(),
                reason: format!("invalid chunk_size {chunk_size}"),
            },
        )
        .await;
        return Err(NexFuseError::Protocol(format!(
            "invalid chunk_size: {chunk_size}"
        )));
    }
    let calc_chunks = chunk_count(size_bytes, chunk_size)?;
    if calc_chunks != expected_chunks {
        return Err(NexFuseError::Protocol(format!(
            "chunk_count mismatch: offered {expected_chunks}, expected {calc_chunks}"
        )));
    }

    if let Err(err) = validate_relative_path(&file_name) {
        let _ = write_json_frame(
            &mut stream,
            &ControlMessage::Reject {
                transfer_id: transfer_id.clone(),
                reason: err.to_string(),
            },
        )
        .await;
        return Err(err);
    }

    #[cfg(feature = "test-hooks")]
    let available = match opts.simulated_available_bytes {
        Some(sim) => sim,
        None => available_space_bytes(&dest_dir)?,
    };
    #[cfg(not(feature = "test-hooks"))]
    let available = available_space_bytes(&dest_dir)?;
    if let Err(err) = check_capacity(size_bytes, opts.safety_margin, available) {
        let _ = write_json_frame(
            &mut stream,
            &ControlMessage::Reject {
                transfer_id: transfer_id.clone(),
                reason: err.to_string(),
            },
        )
        .await;
        return Err(err);
    }

    // 3. Explicit receiver approval.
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
            &mut stream,
            &ControlMessage::Reject {
                transfer_id,
                reason: "rejected by receiver".into(),
            },
        )
        .await;
        return Err(NexFuseError::Rejected("rejected by receiver".into()));
    }

    let mut staging = StagingFile::create(
        &dest_dir,
        &file_name,
        &transfer_id,
        size_bytes,
        opts.overwrite,
    )?;
    write_json_frame(
        &mut stream,
        &ControlMessage::Accept {
            transfer_id: transfer_id.clone(),
            session_id: None,
            session_token: None,
            missing_chunks: None,
        },
    )
    .await?;

    // 4. Receive bounded chunks, verify BLAKE3 per chunk, write by checked offset, send ACK.
    let start = Instant::now();
    let mut bytes_received: u64 = 0;
    let mut buf = vec![0u8; chunk_size];

    for idx in 0..expected_chunks {
        let header: ChunkHeader = read_json_frame(&mut stream).await?;
        if header.transfer_id != transfer_id || header.chunk_index != idx {
            return Err(NexFuseError::Protocol(format!(
                "unexpected chunk header: idx={}, expected={idx}",
                header.chunk_index
            )));
        }
        let expected_offset = idx
            .checked_mul(chunk_size as u64)
            .ok_or_else(|| NexFuseError::Protocol("chunk offset overflow".into()))?;
        if header.offset != expected_offset || header.length == 0 || header.length > chunk_size {
            return Err(NexFuseError::Protocol("invalid chunk bounds".into()));
        }

        let payload = &mut buf[..header.length];
        stream.read_exact(payload).await?;

        let actual_chunk_hash = blake3_hex(payload);
        if actual_chunk_hash != header.blake3_hex {
            let _ = write_json_frame(
                &mut stream,
                &ControlMessage::Error {
                    code: "CHUNK_INTEGRITY_MISMATCH".into(),
                    message: format!("chunk {idx} hash mismatch"),
                },
            )
            .await;
            return Err(NexFuseError::IntegrityMismatch {
                expected: header.blake3_hex,
                actual: actual_chunk_hash,
            });
        }

        staging.write_chunk_at(header.offset, payload)?;
        bytes_received = bytes_received
            .checked_add(header.length as u64)
            .ok_or_else(|| NexFuseError::Protocol("bytes_received overflow".into()))?;

        write_json_frame(
            &mut stream,
            &ControlMessage::Ack {
                transfer_id: transfer_id.clone(),
                chunk_index: idx,
                lease_generation: 0,
                duplicate: false,
            },
        )
        .await?;

        let elapsed = start.elapsed().as_secs_f64().max(1e-6);
        let speed = (bytes_received as f64 / (1024.0 * 1024.0)) / elapsed;
        let remaining = size_bytes.saturating_sub(bytes_received) as f64 / (1024.0 * 1024.0);
        let eta = if speed > 0.0 { remaining / speed } else { 0.0 };
        on_progress(ProgressUpdate {
            bytes_done: bytes_received,
            total_bytes: size_bytes,
            speed_mib_per_sec: speed,
            eta_seconds: eta,
        });
    }

    // 5. Flush, verify whole-file BLAKE3, and atomically publish.
    let (verified_size, output_path) = staging.verify_and_publish(&expected_blake3)?;
    write_json_frame(
        &mut stream,
        &ControlMessage::Complete {
            transfer_id: transfer_id.clone(),
            verified_blake3: expected_blake3.clone(),
            bytes_received: verified_size,
        },
    )
    .await?;

    Ok(ReceiveReport {
        transfer_id,
        output_path,
        bytes_received: verified_size,
        verified_blake3: expected_blake3,
        elapsed_secs: start.elapsed().as_secs_f64(),
    })
}

/// Sends a single file to a receiver using pinned TLS and bounded 4 MiB streaming chunks.
pub async fn send_file<P>(opts: SendOptions, mut on_progress: P) -> Result<SendReport, NexFuseError>
where
    P: FnMut(ProgressUpdate),
{
    if opts.chunk_size == 0 || opts.chunk_size > DEFAULT_CHUNK_SIZE {
        return Err(NexFuseError::Protocol(format!(
            "chunk_size must be in 1..={DEFAULT_CHUNK_SIZE}"
        )));
    }
    if !opts.file_path.is_file() {
        return Err(NexFuseError::InvalidPath(format!(
            "source file not found or not a file: {}",
            opts.file_path.display()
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
    let transfer_id = Uuid::new_v4().to_string();

    let tls_config = build_pinned_client_config(&opts.expected_fingerprint)?;
    let connector = TlsConnector::from(tls_config);
    let server_name = ServerName::try_from(opts.server_name.clone())
        .map_err(|_| NexFuseError::Tls(format!("invalid server name: {}", opts.server_name)))?;

    let tcp = TcpStream::connect(opts.target_addr).await?;
    let mut stream = connector
        .connect(server_name, tcp)
        .await
        .map_err(|e| NexFuseError::Tls(format!("client tls connect: {e}")))?;

    // 1. Exchange HELLO.
    write_json_frame(
        &mut stream,
        &ControlMessage::Hello {
            protocol_version: PROTOCOL_VERSION,
            device_name: opts.device_name,
        },
    )
    .await?;

    let reply: ControlMessage = read_json_frame(&mut stream).await?;
    match reply {
        ControlMessage::Hello {
            protocol_version, ..
        } if protocol_version == PROTOCOL_VERSION => {}
        ControlMessage::Error { code, message } => {
            return Err(NexFuseError::Protocol(format!("{code}: {message}")));
        }
        other => {
            return Err(NexFuseError::Protocol(format!(
                "unexpected HELLO reply: {other:?}"
            )));
        }
    }

    // 2. Send OFFER & await explicit ACCEPT.
    write_json_frame(
        &mut stream,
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

    let decision: ControlMessage = read_json_frame(&mut stream).await?;
    match decision {
        ControlMessage::Accept { .. } => {}
        ControlMessage::Reject { reason, .. } => {
            return Err(NexFuseError::Rejected(reason));
        }
        ControlMessage::Error { code, message } => {
            return Err(NexFuseError::Protocol(format!("{code}: {message}")));
        }
        other => {
            return Err(NexFuseError::Protocol(format!(
                "unexpected OFFER reply: {other:?}"
            )));
        }
    }

    // 3. Stream chunks with a single bounded reusable buffer.
    let start = Instant::now();
    let mut file = File::open(&opts.file_path)?;
    let mut buf = vec![0u8; opts.chunk_size];
    let mut bytes_sent: u64 = 0;

    for idx in 0..total_chunks {
        let offset = idx
            .checked_mul(opts.chunk_size as u64)
            .ok_or_else(|| NexFuseError::Protocol("offset overflow".into()))?;
        let to_read = (size_bytes - offset).min(opts.chunk_size as u64) as usize;
        let slice = &mut buf[..to_read];
        file.read_exact(slice)?;

        let chunk_hash = blake3_hex(slice);
        // Optional test-only bit-flip AFTER hashing (compiled only with `--features test-hooks`).
        #[cfg(feature = "test-hooks")]
        if opts.corrupt_chunk_index == Some(idx) && !slice.is_empty() {
            slice[0] ^= 0xFF;
        }

        let header = ChunkHeader {
            transfer_id: transfer_id.clone(),
            chunk_index: idx,
            offset,
            length: to_read,
            blake3_hex: chunk_hash,
            path_id: Some("single-path".into()),
            lease_generation: 0,
        };
        write_json_frame(&mut stream, &header).await?;
        stream.write_all(slice).await?;
        stream.flush().await?;

        let ack: ControlMessage = read_json_frame(&mut stream).await?;
        match ack {
            ControlMessage::Ack { chunk_index, .. } if chunk_index == idx => {}
            ControlMessage::Error { code, message } => {
                return Err(NexFuseError::Protocol(format!("{code}: {message}")));
            }
            other => {
                return Err(NexFuseError::Protocol(format!(
                    "expected ACK for chunk {idx}, got {other:?}"
                )));
            }
        }

        bytes_sent = bytes_sent
            .checked_add(to_read as u64)
            .ok_or_else(|| NexFuseError::Protocol("bytes_sent overflow".into()))?;
        let elapsed = start.elapsed().as_secs_f64().max(1e-6);
        let speed = (bytes_sent as f64 / (1024.0 * 1024.0)) / elapsed;
        let remaining = size_bytes.saturating_sub(bytes_sent) as f64 / (1024.0 * 1024.0);
        let eta = if speed > 0.0 { remaining / speed } else { 0.0 };
        on_progress(ProgressUpdate {
            bytes_done: bytes_sent,
            total_bytes: size_bytes,
            speed_mib_per_sec: speed,
            eta_seconds: eta,
        });
    }

    // 4. Await receiver COMPLETE receipt.
    let done: ControlMessage = read_json_frame(&mut stream).await?;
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
            Ok(SendReport {
                transfer_id,
                bytes_sent,
                expected_blake3,
                verified_blake3,
                elapsed_secs: start.elapsed().as_secs_f64(),
            })
        }
        ControlMessage::Error { code, message } => {
            Err(NexFuseError::Protocol(format!("{code}: {message}")))
        }
        other => Err(NexFuseError::Protocol(format!(
            "expected COMPLETE, got {other:?}"
        ))),
    }
}

/// Default safety headroom helper re-exported for callers.
pub fn default_safety_margin() -> u64 {
    DEFAULT_STORAGE_SAFETY_MARGIN
}

/// Helper to create a default receiver configuration bound to an address and destination directory.
pub fn default_receive_options(bind_addr: SocketAddr, dest_dir: &Path) -> ReceiveOptions {
    ReceiveOptions {
        bind_addr,
        dest_dir: dest_dir.to_path_buf(),
        device_name: std::env::var("COMPUTERNAME").unwrap_or_else(|_| "nexfuse-receiver".into()),
        overwrite: false,
        safety_margin: DEFAULT_STORAGE_SAFETY_MARGIN,
        #[cfg(feature = "test-hooks")]
        simulated_available_bytes: None,
        subject_alt_names: vec!["localhost".into(), "127.0.0.1".into()],
    }
}

/// Helper to silence unused Arc warnings when callers share configs later.
pub fn _tls_shared_marker() -> Arc<()> {
    Arc::new(())
}
