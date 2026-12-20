//! Chunking, small-file batching, FIFO baseline scheduler, adaptive DRR, and work stealing.
//! Multipath dispatch and tail-aware scheduling are implemented in Phases 3–4.

pub use nexfuse_core::{
    DEFAULT_CHUNK_SIZE, GLOBAL_PAYLOAD_BUFFER_BUDGET, INITIAL_IN_FLIGHT_PER_PATH,
    MAX_BATCH_PAYLOAD, SMALL_FILE_THRESHOLD,
};
