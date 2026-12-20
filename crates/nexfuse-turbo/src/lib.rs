//! Chunking, small-file batching, FIFO baseline scheduler, tail-aware work stealing, and simulator.

pub mod scheduler;
pub mod simulator;

pub use nexfuse_core::{
    DEFAULT_CHUNK_SIZE, GLOBAL_PAYLOAD_BUFFER_BUDGET, INITIAL_IN_FLIGHT_PER_PATH,
    MAX_BATCH_PAYLOAD, SMALL_FILE_THRESHOLD,
};
