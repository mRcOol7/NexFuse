//! Intelligent pull-based multipath chunk scheduler (no speculative hedging — P1 deferred).

use nexfuse_core::{GLOBAL_PAYLOAD_BUFFER_BUDGET, INITIAL_IN_FLIGHT_PER_PATH};
use std::collections::{HashMap, VecDeque};

/// Scheduling strategy selectable at runtime.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SchedulingPolicy {
    /// Simple shared FIFO pull queue baseline (no tail avoidance).
    Fifo,
    /// Dynamic pull where any free worker takes the next pending chunk.
    NaivePull,
    /// Prefers higher-throughput paths when multiple workers are ready.
    ThroughputAware,
    /// Shared pull queue with makespan-aware tail avoidance (default P0 target).
    TailAware,
}

/// Lifecycle state of a logical file chunk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChunkState {
    Pending,
    Leased,
    Complete,
    Failed,
}

/// Logical chunk descriptor inside the scheduler.
#[derive(Debug, Clone)]
pub struct ChunkTask {
    pub index: u64,
    pub offset: u64,
    pub length: usize,
    pub state: ChunkState,
    pub retries: u32,
}

/// Active lease granted to a specific path worker.
#[derive(Debug, Clone)]
pub struct ChunkLease {
    pub chunk_index: u64,
    pub offset: u64,
    pub length: usize,
    pub path_id: String,
    pub generation: u64,
    pub issued_at_ms: u64,
    pub deadline_ms: u64,
}

/// Live metrics tracked per authenticated path.
#[derive(Debug, Clone)]
pub struct PathState {
    pub path_id: String,
    pub active: bool,
    pub goodput_bytes_per_sec: f64,
    pub rtt_ms: f64,
    pub max_in_flight: usize,
    pub in_flight_chunks: usize,
    pub completed_chunks: u64,
    pub unique_bytes: u64,
    pub failed_attempts: u64,
    pub duplicate_acks: u64,
    pub idle_reason: Option<String>,
}

impl PathState {
    pub fn new(path_id: impl Into<String>, initial_goodput_bps: f64) -> Self {
        Self {
            path_id: path_id.into(),
            active: true,
            goodput_bytes_per_sec: initial_goodput_bps.max(1.0),
            rtt_ms: 0.0,
            max_in_flight: INITIAL_IN_FLIGHT_PER_PATH,
            in_flight_chunks: 0,
            completed_chunks: 0,
            unique_bytes: 0,
            failed_attempts: 0,
            duplicate_acks: 0,
            idle_reason: None,
        }
    }

    pub fn update_goodput(&mut self, bytes: u64, elapsed_ms: u64) {
        if elapsed_ms == 0 {
            return;
        }
        let sample = (bytes as f64) / (elapsed_ms as f64 / 1000.0);
        // Smoothed EWMA to prevent rapid oscillation.
        self.goodput_bytes_per_sec = self.goodput_bytes_per_sec * 0.6 + sample * 0.4;
    }

    /// Adapts in-flight window size within `[1, 8]` based on relative throughput & failures.
    pub fn adapt_window(&mut self, receiver_backpressure: bool) {
        if receiver_backpressure {
            self.max_in_flight = 1;
            return;
        }
        if self.failed_attempts >= 2 {
            self.max_in_flight = (self.max_in_flight.saturating_sub(1)).max(1);
        } else if self.goodput_bytes_per_sec >= 50.0 * 1024.0 * 1024.0 {
            self.max_in_flight = 8;
        } else if self.goodput_bytes_per_sec >= 10.0 * 1024.0 * 1024.0 {
            self.max_in_flight = 4;
        } else {
            self.max_in_flight = 2;
        }
    }
}

/// Transfer-level scheduler state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SchedulerStatus {
    Running,
    Paused,
    Completed,
    Failed,
}

/// Result of attempting to acknowledge a chunk lease.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AckOutcome {
    Committed,
    DuplicateIgnored,
    StaleGenerationIgnored,
    UnknownChunk,
}

/// Single-owner logical chunk scheduler supporting pull workers, leases, tail awareness,
/// backpressure, duplicate suppression, and global buffer budgeting.
#[derive(Debug)]
pub struct ChunkScheduler {
    pub policy: SchedulingPolicy,
    pub total_bytes: u64,
    pub buffer_budget: usize,
    pub in_flight_bytes: usize,
    pub max_retries: u32,
    pub lease_timeout_ms: u64,
    pub receiver_credits: usize,
    pub unique_durable_bytes: u64,
    pub duplicate_chunks_dropped: u64,
    pub retries_issued: u64,
    next_generation: u64,
    chunks: Vec<ChunkTask>,
    pending: VecDeque<u64>,
    leases: HashMap<u64, ChunkLease>,
    paths: HashMap<String, PathState>,
    pub status: SchedulerStatus,
}

impl ChunkScheduler {
    pub fn new(total_bytes: u64, chunk_size: usize, policy: SchedulingPolicy) -> Self {
        let mut chunks = Vec::new();
        let mut pending = VecDeque::new();
        if total_bytes > 0 && chunk_size > 0 {
            let mut offset = 0u64;
            let mut idx = 0u64;
            while offset < total_bytes {
                let len = (total_bytes - offset).min(chunk_size as u64) as usize;
                chunks.push(ChunkTask {
                    index: idx,
                    offset,
                    length: len,
                    state: ChunkState::Pending,
                    retries: 0,
                });
                pending.push_back(idx);
                offset += len as u64;
                idx += 1;
            }
        }
        let status = if chunks.is_empty() {
            SchedulerStatus::Completed
        } else {
            SchedulerStatus::Running
        };
        Self {
            policy,
            total_bytes,
            buffer_budget: GLOBAL_PAYLOAD_BUFFER_BUDGET,
            in_flight_bytes: 0,
            max_retries: 5,
            lease_timeout_ms: 10_000,
            receiver_credits: 64,
            unique_durable_bytes: 0,
            duplicate_chunks_dropped: 0,
            retries_issued: 0,
            next_generation: 1,
            chunks,
            pending,
            leases: HashMap::new(),
            paths: HashMap::new(),
            status,
        }
    }

    pub fn register_path(&mut self, path: PathState) {
        self.paths.insert(path.path_id.clone(), path);
        if self.status == SchedulerStatus::Paused && self.has_active_path() {
            self.status = SchedulerStatus::Running;
        }
    }

    pub fn set_path_speed(&mut self, path_id: &str, goodput_bps: f64) {
        if let Some(p) = self.paths.get_mut(path_id) {
            p.goodput_bytes_per_sec = goodput_bps.max(1.0);
        }
    }

    pub fn disconnect_path(&mut self, path_id: &str) {
        if let Some(p) = self.paths.get_mut(path_id) {
            p.active = false;
            p.in_flight_chunks = 0;
            p.idle_reason = Some("Disconnected".into());
        }
        let to_requeue: Vec<u64> = self
            .leases
            .iter()
            .filter(|(_, l)| l.path_id == path_id)
            .map(|(&idx, _)| idx)
            .collect();
        for idx in to_requeue {
            self.requeue_chunk(idx);
        }
        if !self.has_active_path() && self.status == SchedulerStatus::Running {
            self.status = SchedulerStatus::Paused;
        }
    }

    pub fn reconnect_path(&mut self, path_id: &str, goodput_bps: Option<f64>) {
        if let Some(p) = self.paths.get_mut(path_id) {
            p.active = true;
            p.idle_reason = None;
            if let Some(bps) = goodput_bps {
                p.goodput_bytes_per_sec = bps.max(1.0);
            }
        }
        if self.status == SchedulerStatus::Paused && self.has_active_path() {
            self.status = SchedulerStatus::Running;
        }
    }

    pub fn has_active_path(&self) -> bool {
        self.paths.values().any(|p| p.active)
    }

    pub fn path(&self, path_id: &str) -> Option<&PathState> {
        self.paths.get(path_id)
    }

    /// Pre-marks already-durable chunk indices as complete (used on resume after restart).
    /// Returns total reused bytes.
    pub fn mark_already_durable(&mut self, durable_indices: &[u64]) -> u64 {
        let set: std::collections::HashSet<u64> = durable_indices.iter().copied().collect();
        let mut reused = 0u64;
        self.pending.retain(|idx| !set.contains(idx));
        for &idx in &set {
            if let Some(task) = self.chunks.get_mut(idx as usize) {
                if task.state != ChunkState::Complete {
                    task.state = ChunkState::Complete;
                    self.unique_durable_bytes =
                        self.unique_durable_bytes.saturating_add(task.length as u64);
                    reused = reused.saturating_add(task.length as u64);
                }
            }
        }
        if self.unique_durable_bytes >= self.total_bytes {
            self.status = SchedulerStatus::Completed;
        }
        reused
    }

    pub fn paths(&self) -> impl Iterator<Item = &PathState> {
        self.paths.values()
    }

    pub fn pending_count(&self) -> usize {
        self.pending.len()
    }

    pub fn completed_count(&self) -> usize {
        self.chunks
            .iter()
            .filter(|c| c.state == ChunkState::Complete)
            .count()
    }

    pub fn total_chunks(&self) -> usize {
        self.chunks.len()
    }

    /// Reclaims any leases whose deadline has passed at `now_ms`.
    pub fn expire_stale_leases(&mut self, now_ms: u64) -> Vec<u64> {
        let expired: Vec<u64> = self
            .leases
            .iter()
            .filter(|(_, l)| now_ms >= l.deadline_ms)
            .map(|(&idx, _)| idx)
            .collect();
        for idx in &expired {
            if let Some(lease) = self.leases.get(idx) {
                if let Some(p) = self.paths.get_mut(&lease.path_id) {
                    p.failed_attempts = p.failed_attempts.saturating_add(1);
                    p.in_flight_chunks = p.in_flight_chunks.saturating_sub(1);
                }
            }
            self.requeue_chunk(*idx);
        }
        expired
    }

    /// Attempts to lease the next eligible chunk to `path_id` at virtual/wall time `now_ms`.
    pub fn lease_next(&mut self, path_id: &str, now_ms: u64) -> Option<ChunkLease> {
        if self.status != SchedulerStatus::Running || self.pending.is_empty() {
            return None;
        }
        if self.receiver_credits == 0 {
            return None;
        }
        let path = self.paths.get(path_id)?;
        if !path.active || path.in_flight_chunks >= path.max_in_flight {
            return None;
        }
        let next_idx = *self.pending.front()?;
        let next_len = self.chunks[next_idx as usize].length;
        if self.in_flight_bytes.saturating_add(next_len) > self.buffer_budget {
            return None;
        }

        // Tail-aware check: do not dispatch to a slow path if leaving it idle finishes sooner.
        if self.policy == SchedulingPolicy::TailAware {
            let assign_eta_s = (next_len as f64) / path.goodput_bytes_per_sec;
            let without_eta_s =
                self.estimate_remaining_without(path_id, self.pending.len(), next_len);
            if assign_eta_s > without_eta_s + 1e-9 {
                if let Some(p) = self.paths.get_mut(path_id) {
                    p.idle_reason = Some("Optimizing completion time".into());
                }
                return None;
            }
        }

        let idx = self.pending.pop_front()?;
        let task = &mut self.chunks[idx as usize];
        task.state = ChunkState::Leased;
        let gen = self.next_generation;
        self.next_generation = self.next_generation.saturating_add(1);

        let lease = ChunkLease {
            chunk_index: idx,
            offset: task.offset,
            length: task.length,
            path_id: path_id.to_string(),
            generation: gen,
            issued_at_ms: now_ms,
            deadline_ms: now_ms.saturating_add(self.lease_timeout_ms),
        };
        self.in_flight_bytes = self.in_flight_bytes.saturating_add(task.length);
        self.receiver_credits = self.receiver_credits.saturating_sub(1);
        self.leases.insert(idx, lease.clone());
        if let Some(p) = self.paths.get_mut(path_id) {
            p.in_flight_chunks = p.in_flight_chunks.saturating_add(1);
            p.idle_reason = None;
        }
        Some(lease)
    }

    /// Estimates minimum completion time (seconds from now) for `remaining_chunks` using all
    /// active paths *except* `excluded_path_id`.
    fn estimate_remaining_without(
        &self,
        excluded_path_id: &str,
        remaining_chunks: usize,
        chunk_bytes: usize,
    ) -> f64 {
        let others: Vec<f64> = self
            .paths
            .values()
            .filter(|p| p.active && p.path_id != excluded_path_id)
            .map(|p| p.goodput_bytes_per_sec)
            .collect();
        if others.is_empty() {
            return f64::INFINITY;
        }
        // Greedy discrete makespan assignment for remaining indivisible chunks.
        let mut finish_times = vec![0.0f64; others.len()];
        for _ in 0..remaining_chunks {
            let mut best_i = 0usize;
            let mut best_t = f64::INFINITY;
            for (i, &rate) in others.iter().enumerate() {
                let candidate = finish_times[i] + (chunk_bytes as f64) / rate;
                if candidate < best_t {
                    best_t = candidate;
                    best_i = i;
                }
            }
            finish_times[best_i] = best_t;
        }
        finish_times.into_iter().fold(0.0f64, f64::max)
    }

    /// Idempotently commits a verified durable ACK for `(chunk_index, generation)`.
    pub fn ack_verified(&mut self, chunk_index: u64, generation: u64, now_ms: u64) -> AckOutcome {
        let Some(task) = self.chunks.get_mut(chunk_index as usize) else {
            return AckOutcome::UnknownChunk;
        };
        if task.state == ChunkState::Complete {
            self.duplicate_chunks_dropped = self.duplicate_chunks_dropped.saturating_add(1);
            return AckOutcome::DuplicateIgnored;
        }
        let Some(active_lease) = self.leases.get(&chunk_index).cloned() else {
            return AckOutcome::StaleGenerationIgnored;
        };
        if active_lease.generation != generation {
            self.duplicate_chunks_dropped = self.duplicate_chunks_dropped.saturating_add(1);
            return AckOutcome::StaleGenerationIgnored;
        }

        self.leases.remove(&chunk_index);
        task.state = ChunkState::Complete;
        let len = task.length;
        self.in_flight_bytes = self.in_flight_bytes.saturating_sub(len);
        self.receiver_credits = self.receiver_credits.saturating_add(1);
        self.unique_durable_bytes = self.unique_durable_bytes.saturating_add(len as u64);

        let elapsed_ms = now_ms.saturating_sub(active_lease.issued_at_ms);
        if let Some(p) = self.paths.get_mut(&active_lease.path_id) {
            p.in_flight_chunks = p.in_flight_chunks.saturating_sub(1);
            p.completed_chunks = p.completed_chunks.saturating_add(1);
            p.unique_bytes = p.unique_bytes.saturating_add(len as u64);
            p.update_goodput(len as u64, elapsed_ms);
        }

        if self.unique_durable_bytes >= self.total_bytes {
            self.status = SchedulerStatus::Completed;
        }
        AckOutcome::Committed
    }

    /// Reports a failed or corrupted attempt; requeues the chunk if retry budget remains.
    pub fn report_failure(&mut self, chunk_index: u64, generation: u64) {
        let Some(lease) = self.leases.get(&chunk_index).cloned() else {
            return;
        };
        if lease.generation != generation {
            return;
        }
        if let Some(p) = self.paths.get_mut(&lease.path_id) {
            p.in_flight_chunks = p.in_flight_chunks.saturating_sub(1);
            p.failed_attempts = p.failed_attempts.saturating_add(1);
        }
        self.requeue_chunk(chunk_index);
    }

    fn requeue_chunk(&mut self, chunk_index: u64) {
        if let Some(lease) = self.leases.remove(&chunk_index) {
            self.in_flight_bytes = self.in_flight_bytes.saturating_sub(lease.length);
            self.receiver_credits = self.receiver_credits.saturating_add(1);
        }
        let Some(task) = self.chunks.get_mut(chunk_index as usize) else {
            return;
        };
        if task.state == ChunkState::Complete {
            return;
        }
        task.retries = task.retries.saturating_add(1);
        if task.retries > self.max_retries {
            task.state = ChunkState::Failed;
            self.status = SchedulerStatus::Failed;
            return;
        }
        task.state = ChunkState::Pending;
        self.retries_issued = self.retries_issued.saturating_add(1);
        self.pending.push_front(chunk_index);
    }
}

/// Queue class for byte-based Deficit Round Robin (DRR) scheduling across mixed workloads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkClass {
    SmallBatch,
    LargeChunk,
}

/// Generic work item queued inside `DrrWorkQueue`.
#[derive(Debug, Clone)]
pub struct WorkItem<T> {
    pub class: WorkClass,
    pub byte_cost: usize,
    pub payload: T,
}

/// Byte-based Deficit Round Robin (DRR) work queue shared by all concurrent path workers.
/// Prevents large 4 MiB chunks from starving small-file batches (and vice versa).
#[derive(Debug)]
pub struct DrrWorkQueue<T> {
    small: VecDeque<WorkItem<T>>,
    large: VecDeque<WorkItem<T>>,
    small_deficit: usize,
    large_deficit: usize,
    small_quantum: usize,
    large_quantum: usize,
    prefer_small: bool,
    pub small_dispatched: u64,
    pub large_dispatched: u64,
}

impl<T> DrrWorkQueue<T> {
    pub fn new(small_quantum: usize, large_quantum: usize) -> Self {
        Self {
            small: VecDeque::new(),
            large: VecDeque::new(),
            small_deficit: 0,
            large_deficit: 0,
            small_quantum: small_quantum.max(1),
            large_quantum: large_quantum.max(1),
            prefer_small: true,
            small_dispatched: 0,
            large_dispatched: 0,
        }
    }

    pub fn push(&mut self, item: WorkItem<T>) {
        match item.class {
            WorkClass::SmallBatch => self.small.push_back(item),
            WorkClass::LargeChunk => self.large.push_back(item),
        }
    }

    pub fn push_front(&mut self, item: WorkItem<T>) {
        match item.class {
            WorkClass::SmallBatch => self.small.push_front(item),
            WorkClass::LargeChunk => self.large.push_front(item),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.small.is_empty() && self.large.is_empty()
    }

    pub fn len(&self) -> usize {
        self.small.len() + self.large.len()
    }

    /// Pops the next eligible work item using byte-based DRR fairness.
    pub fn pop_next(&mut self) -> Option<WorkItem<T>> {
        if self.is_empty() {
            return None;
        }
        // Fast paths when only one class has pending work.
        if self.small.is_empty() {
            let item = self.large.pop_front()?;
            self.large_dispatched += 1;
            return Some(item);
        }
        if self.large.is_empty() {
            let item = self.small.pop_front()?;
            self.small_dispatched += 1;
            return Some(item);
        }

        // Bounded DRR rounds so neither class can starve.
        for _ in 0..8 {
            if self.prefer_small {
                self.small_deficit = self.small_deficit.saturating_add(self.small_quantum);
                if let Some(front) = self.small.front() {
                    if front.byte_cost <= self.small_deficit {
                        let item = self.small.pop_front()?;
                        self.small_deficit = self.small_deficit.saturating_sub(item.byte_cost);
                        self.small_dispatched += 1;
                        self.prefer_small = false;
                        return Some(item);
                    }
                }
                self.prefer_small = false;
            } else {
                self.large_deficit = self.large_deficit.saturating_add(self.large_quantum);
                if let Some(front) = self.large.front() {
                    if front.byte_cost <= self.large_deficit {
                        let item = self.large.pop_front()?;
                        self.large_deficit = self.large_deficit.saturating_sub(item.byte_cost);
                        self.large_dispatched += 1;
                        self.prefer_small = true;
                        return Some(item);
                    }
                }
                self.prefer_small = true;
            }
        }
        let item = self.small.pop_front().or_else(|| self.large.pop_front())?;
        match item.class {
            WorkClass::SmallBatch => self.small_dispatched += 1,
            WorkClass::LargeChunk => self.large_dispatched += 1,
        }
        Some(item)
    }
}

#[cfg(test)]
mod drr_tests {
    use super::*;

    #[test]
    fn drr_balances_small_batches_and_large_chunks() {
        let mut q = DrrWorkQueue::new(1024 * 1024, 4 * 1024 * 1024);
        for i in 0..4 {
            q.push(WorkItem {
                class: WorkClass::LargeChunk,
                byte_cost: 4 * 1024 * 1024,
                payload: format!("large-{i}"),
            });
            q.push(WorkItem {
                class: WorkClass::SmallBatch,
                byte_cost: 512 * 1024,
                payload: format!("small-{i}"),
            });
        }
        let mut seen = Vec::new();
        while let Some(it) = q.pop_next() {
            seen.push(it.payload);
        }
        assert_eq!(seen.len(), 8);
        assert_eq!(q.small_dispatched, 4);
        assert_eq!(q.large_dispatched, 4);
        // Verify alternation (small batch is never starved behind all large chunks).
        assert!(seen[0].starts_with("small-"));
        assert!(seen[1].starts_with("large-"));
    }
}
