//! Shared NexFuse domain types, confirmed defaults, errors, protocol envelopes, and helpers.

pub mod contracts;
pub mod session;

use serde::{Deserialize, Serialize};
use thiserror::Error;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

/// Default configurable development TCP port.
pub const DEFAULT_PORT: u16 = 45870;

/// Default logical chunk size (4 MiB).
pub const DEFAULT_CHUNK_SIZE: usize = 4 * 1024 * 1024;

/// Small-file batching threshold (64 KiB).
pub const SMALL_FILE_THRESHOLD: usize = 64 * 1024;

/// Maximum small-file batch payload (1 MiB).
pub const MAX_BATCH_PAYLOAD: usize = 1024 * 1024;

/// Maximum control frame size (1 MiB).
pub const MAX_CONTROL_FRAME_BYTES: usize = 1024 * 1024;

/// Initial in-flight chunks per path worker.
pub const INITIAL_IN_FLIGHT_PER_PATH: usize = 4;

/// Global payload buffer budget per process (64 MiB).
pub const GLOBAL_PAYLOAD_BUFFER_BUDGET: usize = 64 * 1024 * 1024;

/// Default safety headroom reserved on receiver destination volume (16 MiB).
pub const DEFAULT_STORAGE_SAFETY_MARGIN: u64 = 16 * 1024 * 1024;

/// Supported protocol major version.
pub const PROTOCOL_VERSION: u16 = 1;

/// Standardized transfer mode names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum TransferMode {
    #[default]
    SmartAuto,
    Turbo,
    Failover,
    Eco,
    Manual,
}

/// Core error type for NexFuse operations.
#[derive(Debug, Error)]
pub enum NexFuseError {
    #[error("invalid path: {0}")]
    InvalidPath(String),
    #[error("insufficient storage: required {required} bytes, available {available} bytes")]
    InsufficientStorage { required: u64, available: u64 },
    #[error("integrity mismatch: expected {expected}, actual {actual}")]
    IntegrityMismatch { expected: String, actual: String },
    #[error("protocol error: {0}")]
    Protocol(String),
    #[error("transfer rejected: {0}")]
    Rejected(String),
    #[error("tls error: {0}")]
    Tls(String),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
}

/// Control-plane message envelope (bounded length-prefixed JSON).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ControlMessage {
    Hello {
        protocol_version: u16,
        device_name: String,
    },
    Offer {
        transfer_id: String,
        file_name: String,
        size_bytes: u64,
        chunk_size: usize,
        chunk_count: u64,
        expected_blake3: String,
    },
    Accept {
        transfer_id: String,
        #[serde(default)]
        session_id: Option<String>,
        #[serde(default)]
        session_token: Option<String>,
        #[serde(default)]
        missing_chunks: Option<Vec<u64>>,
    },
    Reject {
        transfer_id: String,
        reason: String,
    },
    /// Authenticates an additional TCP/TLS connection into an approved transfer session.
    PathJoin {
        transfer_id: String,
        session_id: String,
        path_id: String,
        session_token: String,
        nonce: String,
        timestamp_ms: u64,
    },
    PathJoined {
        transfer_id: String,
        session_id: String,
        path_id: String,
    },
    Heartbeat {
        session_id: String,
        path_id: String,
        seq: u64,
        timestamp_ms: u64,
    },
    HeartbeatAck {
        session_id: String,
        path_id: String,
        seq: u64,
        timestamp_ms: u64,
    },
    Goodbye {
        session_id: String,
        path_id: String,
        reason: String,
    },
    Cancel {
        transfer_id: String,
        reason: String,
    },
    Ack {
        transfer_id: String,
        chunk_index: u64,
        #[serde(default)]
        lease_generation: u64,
        #[serde(default)]
        duplicate: bool,
    },
    Complete {
        transfer_id: String,
        verified_blake3: String,
        bytes_received: u64,
    },
    Error {
        code: String,
        message: String,
    },
}

/// Header sent immediately before each raw chunk payload on the data stream.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChunkHeader {
    pub transfer_id: String,
    pub chunk_index: u64,
    pub offset: u64,
    pub length: usize,
    pub blake3_hex: String,
    #[serde(default)]
    pub path_id: Option<String>,
    #[serde(default)]
    pub lease_generation: u64,
}

/// Writes a bounded length-prefixed JSON message.
pub async fn write_json_frame<W, T>(writer: &mut W, value: &T) -> Result<(), NexFuseError>
where
    W: AsyncWrite + Unpin,
    T: Serialize,
{
    let payload =
        serde_json::to_vec(value).map_err(|e| NexFuseError::Protocol(format!("serialize: {e}")))?;
    if payload.len() > MAX_CONTROL_FRAME_BYTES {
        return Err(NexFuseError::Protocol(format!(
            "frame size {} exceeds limit {}",
            payload.len(),
            MAX_CONTROL_FRAME_BYTES
        )));
    }
    let len_be = (payload.len() as u32).to_be_bytes();
    writer.write_all(&len_be).await?;
    writer.write_all(&payload).await?;
    writer.flush().await?;
    Ok(())
}

/// Reads a bounded length-prefixed JSON message.
pub async fn read_json_frame<R, T>(reader: &mut R) -> Result<T, NexFuseError>
where
    R: AsyncRead + Unpin,
    T: for<'de> Deserialize<'de>,
{
    let mut len_buf = [0u8; 4];
    reader.read_exact(&mut len_buf).await?;
    let len = u32::from_be_bytes(len_buf) as usize;
    if len == 0 || len > MAX_CONTROL_FRAME_BYTES {
        return Err(NexFuseError::Protocol(format!(
            "invalid frame length: {len} (max {MAX_CONTROL_FRAME_BYTES})"
        )));
    }
    let mut buf = vec![0u8; len];
    reader.read_exact(&mut buf).await?;
    serde_json::from_slice(&buf).map_err(|e| NexFuseError::Protocol(format!("deserialize: {e}")))
}

/// Computes the BLAKE3 hex digest for a byte slice.
pub fn blake3_hex(data: &[u8]) -> String {
    blake3::hash(data).to_hex().to_string()
}

/// Encodes raw bytes as lowercase hexadecimal.
pub fn hex_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

/// Computes chunk count for a file of `size_bytes` using checked arithmetic.
pub fn chunk_count(size_bytes: u64, chunk_size: usize) -> Result<u64, NexFuseError> {
    if chunk_size == 0 {
        return Err(NexFuseError::Protocol("chunk_size must be > 0".into()));
    }
    if size_bytes == 0 {
        return Ok(0);
    }
    let cs = chunk_size as u64;
    let adjusted = size_bytes
        .checked_add(cs - 1)
        .ok_or_else(|| NexFuseError::Protocol("file size overflow".into()))?;
    Ok(adjusted / cs)
}

/// Formats byte counts using binary units (KiB, MiB, GiB).
pub fn format_bytes(bytes: u64) -> String {
    const KIB: f64 = 1024.0;
    const MIB: f64 = KIB * 1024.0;
    const GIB: f64 = MIB * 1024.0;
    let b = bytes as f64;
    if b >= GIB {
        format!("{:.2} GiB", b / GIB)
    } else if b >= MIB {
        format!("{:.2} MiB", b / MIB)
    } else if b >= KIB {
        format!("{:.2} KiB", b / KIB)
    } else {
        format!("{bytes} B")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chunk_count_handles_empty_exact_and_remainder() {
        assert_eq!(chunk_count(0, DEFAULT_CHUNK_SIZE).unwrap(), 0);
        assert_eq!(chunk_count(1, DEFAULT_CHUNK_SIZE).unwrap(), 1);
        assert_eq!(
            chunk_count(DEFAULT_CHUNK_SIZE as u64, DEFAULT_CHUNK_SIZE).unwrap(),
            1
        );
        assert_eq!(
            chunk_count(DEFAULT_CHUNK_SIZE as u64 + 1, DEFAULT_CHUNK_SIZE).unwrap(),
            2
        );
    }

    #[test]
    fn chunk_count_rejects_zero_and_overflow() {
        assert!(chunk_count(10, 0).is_err());
        assert!(chunk_count(u64::MAX, 4).is_err());
    }

    #[tokio::test]
    async fn json_frame_roundtrip_and_bounds() {
        let msg = ControlMessage::Hello {
            protocol_version: PROTOCOL_VERSION,
            device_name: "test-peer".into(),
        };
        let (mut tx, mut rx) = tokio::io::duplex(4096);
        write_json_frame(&mut tx, &msg).await.unwrap();
        let decoded: ControlMessage = read_json_frame(&mut rx).await.unwrap();
        match decoded {
            ControlMessage::Hello {
                protocol_version,
                device_name,
            } => {
                assert_eq!(protocol_version, PROTOCOL_VERSION);
                assert_eq!(device_name, "test-peer");
            }
            other => panic!("unexpected message: {other:?}"),
        }
    }

    #[tokio::test]
    async fn json_frame_rejects_oversized_length() {
        let (mut tx, mut rx) = tokio::io::duplex(64);
        let too_big = (MAX_CONTROL_FRAME_BYTES as u32 + 1).to_be_bytes();
        tx.write_all(&too_big).await.unwrap();
        let res: Result<ControlMessage, _> = read_json_frame(&mut rx).await;
        assert!(res.is_err());
    }
}
