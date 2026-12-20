//! Deterministic virtual-clock multipath scheduler simulator (Scenarios A–G).
//! NOTE: These are **simulated** discrete-event results, NOT physical-network benchmarks.

use crate::scheduler::{ChunkScheduler, PathState, SchedulerStatus, SchedulingPolicy};
use std::collections::HashMap;

/// Simulated network path definition.
#[derive(Debug, Clone)]
pub struct SimPath {
    pub id: String,
    /// Throughput in bytes per second.
    pub speed_bps: f64,
    /// Optional latency added per chunk ACK (ms).
    pub latency_ms: u64,
}

/// Summary produced by a deterministic simulation run.
#[derive(Debug, Clone)]
pub struct SimResult {
    pub scenario: String,
    pub policy: String,
    pub completion_secs: f64,
    pub total_bytes: u64,
    pub unique_durable_bytes: u64,
    pub chunks_per_path: HashMap<String, u64>,
    pub retries: u64,
    pub duplicates_dropped: u64,
    pub status: SchedulerStatus,
}

/// Runs a discrete-event simulation with a controllable virtual clock (no wall sleeps).
pub fn simulate_transfer(
    scenario: &str,
    total_bytes: u64,
    chunk_size: usize,
    paths: &[SimPath],
    policy: SchedulingPolicy,
    fixed_allocation: Option<&HashMap<String, usize>>,
) -> SimResult {
    let mut sched = ChunkScheduler::new(total_bytes, chunk_size, policy);
    // Use 1 in-flight per path in the idealized discrete-event model so completions match
    // the exact analytical formulas in NexFuse.md §56.2.
    for p in paths {
        let mut ps = PathState::new(&p.id, p.speed_bps);
        ps.max_in_flight = 1;
        sched.register_path(ps);
    }

    let mut path_busy_until: HashMap<String, u64> =
        paths.iter().map(|p| (p.id.clone(), 0)).collect();
    let mut active_leases: Vec<(u64, String, u64, u64)> = Vec::new(); // (finish_ms, path_id, chunk_idx, gen)
    let mut fixed_left: HashMap<String, usize> = fixed_allocation.cloned().unwrap_or_default();

    let mut now_ms: u64 = 0;
    let max_steps = 100_000;
    for _ in 0..max_steps {
        // 1. Complete any leases finishing at `now_ms`.
        let mut remaining = Vec::new();
        for (finish, pid, cidx, gen) in active_leases {
            if finish <= now_ms {
                let _ = sched.ack_verified(cidx, gen, now_ms);
            } else {
                remaining.push((finish, pid, cidx, gen));
            }
        }
        active_leases = remaining;

        if sched.status == SchedulerStatus::Completed || sched.status == SchedulerStatus::Failed {
            break;
        }

        // 2. Dispatch free workers (fastest first for ThroughputAware/TailAware).
        let mut ordered: Vec<&SimPath> = paths.iter().collect();
        if matches!(
            policy,
            SchedulingPolicy::ThroughputAware | SchedulingPolicy::TailAware
        ) {
            ordered.sort_by(|a, b| b.speed_bps.total_cmp(&a.speed_bps));
        }

        for p in ordered {
            let busy_until = *path_busy_until.get(&p.id).unwrap_or(&0);
            if busy_until > now_ms {
                continue;
            }
            if fixed_allocation.is_some() {
                let left = fixed_left.get(&p.id).copied().unwrap_or(0);
                if left == 0 {
                    continue;
                }
            }
            if let Some(lease) = sched.lease_next(&p.id, now_ms) {
                if let Some(left) = fixed_left.get_mut(&p.id) {
                    *left = left.saturating_sub(1);
                }
                let transfer_ms = ((lease.length as f64 / p.speed_bps) * 1000.0).round() as u64;
                let finish_ms = now_ms + transfer_ms.max(1) + p.latency_ms;
                path_busy_until.insert(p.id.clone(), finish_ms);
                active_leases.push((finish_ms, p.id.clone(), lease.chunk_index, lease.generation));
            }
        }

        // 3. Advance virtual clock to the next completion event.
        if let Some(next_ms) = active_leases.iter().map(|(t, _, _, _)| *t).min() {
            now_ms = next_ms;
        } else {
            break;
        }
    }

    let chunks_per_path = sched
        .paths()
        .map(|p| (p.path_id.clone(), p.completed_chunks))
        .collect();

    SimResult {
        scenario: scenario.to_string(),
        policy: format!("{policy:?}"),
        completion_secs: now_ms as f64 / 1000.0,
        total_bytes,
        unique_durable_bytes: sched.unique_durable_bytes,
        chunks_per_path,
        retries: sched.retries_issued,
        duplicates_dropped: sched.duplicate_chunks_dropped,
        status: sched.status,
    }
}

/// Runs Scenario A (12 MB, 1 MB chunks, Ethernet 8 MB/s, Hotspot 1 MB/s) across all four policies.
pub fn run_scenario_a() -> Vec<SimResult> {
    let mb = 1024 * 1024;
    let total = 12 * mb as u64;
    let eth = SimPath {
        id: "Ethernet".into(),
        speed_bps: 8.0 * mb as f64,
        latency_ms: 0,
    };
    let hot = SimPath {
        id: "Hotspot".into(),
        speed_bps: 1.0 * mb as f64,
        latency_ms: 0,
    };
    let mut fixed = HashMap::new();
    fixed.insert("Ethernet".into(), 8usize);
    fixed.insert("Hotspot".into(), 4usize);

    vec![
        simulate_transfer(
            "A-Fixed(8/4)",
            total,
            mb,
            &[eth.clone(), hot.clone()],
            SchedulingPolicy::Fifo,
            Some(&fixed),
        ),
        simulate_transfer(
            "A-EthernetOnly",
            total,
            mb,
            std::slice::from_ref(&eth),
            SchedulingPolicy::Fifo,
            None,
        ),
        simulate_transfer(
            "A-NaivePull",
            total,
            mb,
            &[eth.clone(), hot.clone()],
            SchedulingPolicy::NaivePull,
            None,
        ),
        simulate_transfer(
            "A-TailAware",
            total,
            mb,
            &[eth, hot],
            SchedulingPolicy::TailAware,
            None,
        ),
    ]
}

/// Runs Scenario B (12 MB, 1 MB chunks, Ethernet 7 MB/s, Wi-Fi 3 MB/s, Hotspot 2 MB/s).
pub fn run_scenario_b() -> SimResult {
    let mb = 1024 * 1024;
    let paths = vec![
        SimPath {
            id: "Ethernet".into(),
            speed_bps: 7.0 * mb as f64,
            latency_ms: 0,
        },
        SimPath {
            id: "Wi-Fi".into(),
            speed_bps: 3.0 * mb as f64,
            latency_ms: 0,
        },
        SimPath {
            id: "Hotspot".into(),
            speed_bps: 2.0 * mb as f64,
            latency_ms: 0,
        },
    ];
    simulate_transfer(
        "B-ThreePaths(7/3/2)",
        12 * mb as u64,
        mb,
        &paths,
        SchedulingPolicy::TailAware,
        None,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scheduler::AckOutcome;

    #[test]
    fn scenario_a_matches_exact_analytical_targets() {
        let results = run_scenario_a();
        assert!((results[0].completion_secs - 4.000).abs() < 1e-3); // Fixed 8/4
        assert!((results[1].completion_secs - 1.500).abs() < 1e-3); // Ethernet only
        assert!((results[2].completion_secs - 2.000).abs() < 1e-3); // Naive pull
        assert!((results[3].completion_secs - 1.375).abs() < 1e-3); // Tail-aware
        assert_eq!(results[3].chunks_per_path.get("Ethernet"), Some(&11));
        assert_eq!(results[3].chunks_per_path.get("Hotspot"), Some(&1));
        for r in results {
            assert_eq!(r.status, SchedulerStatus::Completed);
            assert_eq!(r.unique_durable_bytes, r.total_bytes);
        }
    }

    #[test]
    fn scenario_b_completes_in_one_second() {
        let r = run_scenario_b();
        assert_eq!(r.status, SchedulerStatus::Completed);
        assert_eq!(r.unique_durable_bytes, r.total_bytes);
        assert!((r.completion_secs - 1.000).abs() < 1e-3);
        assert_eq!(r.chunks_per_path.get("Ethernet"), Some(&7));
        assert_eq!(r.chunks_per_path.get("Wi-Fi"), Some(&3));
        assert_eq!(r.chunks_per_path.get("Hotspot"), Some(&2));
    }

    #[test]
    fn scenario_c_speed_ratios_2_8_100() {
        let mb = 1024 * 1024;
        for ratio in [2.0, 8.0, 100.0] {
            let paths = vec![
                SimPath {
                    id: "Fast".into(),
                    speed_bps: ratio * mb as f64,
                    latency_ms: 0,
                },
                SimPath {
                    id: "Slow".into(),
                    speed_bps: 1.0 * mb as f64,
                    latency_ms: 0,
                },
            ];
            let r = simulate_transfer(
                "ratio",
                20 * mb as u64,
                mb,
                &paths,
                SchedulingPolicy::TailAware,
                None,
            );
            assert_eq!(r.status, SchedulerStatus::Completed);
            assert_eq!(r.unique_durable_bytes, r.total_bytes);
            assert!(r.chunks_per_path["Fast"] >= r.chunks_per_path["Slow"]);
        }
    }

    #[test]
    fn scenario_d_dynamic_speed_change_redistributes_work() {
        let mb = 1024 * 1024;
        let mut sched = ChunkScheduler::new(10 * mb as u64, mb, SchedulingPolicy::TailAware);
        sched.register_path(PathState::new("A", 8.0 * mb as f64));
        sched.register_path(PathState::new("B", 2.0 * mb as f64));
        let l1 = sched.lease_next("A", 0).unwrap();
        let l2 = sched.lease_next("B", 0).unwrap();
        assert_eq!(
            sched.ack_verified(l1.chunk_index, l1.generation, 125),
            AckOutcome::Committed
        );
        assert_eq!(
            sched.ack_verified(l2.chunk_index, l2.generation, 200),
            AckOutcome::Committed
        );
        // Flip speeds mid-transfer AFTER prior ACKs settle: A drops to 1 MB/s, B jumps to 10 MB/s.
        sched.set_path_speed("A", 1.0 * mb as f64);
        sched.set_path_speed("B", 10.0 * mb as f64);
        // With 8 chunks left, B finishes all 8 in 0.8s < A's 1.0s for 1 chunk, so A stays idle!
        assert!(sched.lease_next("A", 200).is_none());
        let lb = sched.lease_next("B", 200).unwrap();
        assert_eq!(lb.path_id, "B");
    }

    #[test]
    fn scenario_e_and_f_disconnect_pause_and_reconnect() {
        let mb = 1024 * 1024;
        let mut sched = ChunkScheduler::new(6 * mb as u64, mb, SchedulingPolicy::TailAware);
        sched.register_path(PathState::new("Eth", 8.0 * mb as f64));
        sched.register_path(PathState::new("WiFi", 2.0 * mb as f64));

        let le = sched.lease_next("Eth", 0).unwrap();
        let lw = sched.lease_next("WiFi", 0).unwrap();
        // E: drop fastest path; its lease must requeue.
        sched.disconnect_path("Eth");
        assert_eq!(sched.status, SchedulerStatus::Running);
        assert_eq!(sched.pending_count(), 5);
        // F: drop remaining path -> Paused.
        sched.disconnect_path("WiFi");
        assert_eq!(sched.status, SchedulerStatus::Paused);
        // Stale ACK from dropped path ignored.
        assert_eq!(
            sched.ack_verified(le.chunk_index, le.generation, 500),
            AckOutcome::StaleGenerationIgnored
        );
        assert_eq!(
            sched.ack_verified(lw.chunk_index, lw.generation, 500),
            AckOutcome::StaleGenerationIgnored
        );
        // Reconnect WiFi -> resumes and finishes all 6 unique chunks.
        sched.reconnect_path("WiFi", Some(4.0 * mb as f64));
        assert_eq!(sched.status, SchedulerStatus::Running);
        while let Some(lease) = sched.lease_next("WiFi", 1000) {
            assert_eq!(
                sched.ack_verified(lease.chunk_index, lease.generation, 1250),
                AckOutcome::Committed
            );
        }
        assert_eq!(sched.status, SchedulerStatus::Completed);
        assert_eq!(sched.unique_durable_bytes, 6 * mb as u64);
    }

    #[test]
    fn scenario_g_duplicates_corruption_expiry_and_backpressure() {
        let mb = 1024 * 1024;
        let mut sched = ChunkScheduler::new(3 * mb as u64, mb, SchedulingPolicy::TailAware);
        sched.register_path(PathState::new("P1", 5.0 * mb as f64));
        sched.receiver_credits = 1; // Simulate slow receiver storage backpressure.

        let l0 = sched.lease_next("P1", 0).unwrap();
        assert!(sched.lease_next("P1", 0).is_none()); // Blocked by receiver credits.

        // Lease expires -> requeued cleanly.
        let expired = sched.expire_stale_leases(sched.lease_timeout_ms + 1);
        assert_eq!(expired, vec![l0.chunk_index]);

        // Re-lease and simulate corrupted attempt.
        let l1 = sched.lease_next("P1", 11_000).unwrap();
        sched.report_failure(l1.chunk_index, l1.generation);
        assert_eq!(sched.pending_count(), 3);

        // Complete chunk 0 validly, then send delayed duplicate ACK -> ignored idempotently.
        let l2 = sched.lease_next("P1", 12_000).unwrap();
        assert_eq!(
            sched.ack_verified(l2.chunk_index, l2.generation, 12_200),
            AckOutcome::Committed
        );
        assert_eq!(
            sched.ack_verified(l2.chunk_index, l2.generation, 12_500),
            AckOutcome::DuplicateIgnored
        );
        assert_eq!(sched.unique_durable_bytes, mb as u64);
    }
}
