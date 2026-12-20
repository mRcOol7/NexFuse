//! Shared NexFuse domain types, confirmed defaults, errors, protocol envelopes, and hexagonal ports.

use serde::{Deserialize, Serialize};
use thiserror::Error;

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
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
}

/// Computes the BLAKE3 hex digest for a byte slice.
pub fn blake3_hex(data: &[u8]) -> String {
    blake3::hash(data).to_hex().to_string()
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
}
