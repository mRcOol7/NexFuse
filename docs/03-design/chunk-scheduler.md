# NexFuse — Chunk Scheduler & Dynamic Work Stealing

**Crate:** `nexfuse-turbo`  
**Requirements:** `FR-04`, `FR-05`, `WS-01`–`WS-08`

## 1. Scheduling Progression
1. **FIFO Baseline (Phase 1–3):** Simple shared logical queue for deterministic correctness and benchmark baseline.
2. **Adaptive Byte-Based DRR (Phase 4):** Deficit Round Robin across small, medium, and large file queues with aging and positive byte quanta so neither small files nor bulk data starve.
3. **Tail-Aware Work Stealing (P0/P1):** Shared logical queue with no permanent path ownership; near completion, leave a slow path idle if assigning another chunk would lengthen predicted makespan.
4. **Bounded Speculative Hedging (P1):** Optional tail-only duplicate attempt (max 1 duplicate/chunk, max 2 concurrent hedges, 5% extra payload budget, >100 ms & >20% predicted saving; disabled on metered paths).

## 2. Dynamic Pull Flow

```mermaid
flowchart TD
  Q["Shared Pending Queue"] --> S["Path-Aware Scheduler"]
  S --> E["Fast Ethernet Worker (4 credits)"]
  S --> W["Wi-Fi Worker (4 credits)"]
  E --> R["Verify & Durable Commit"]
  W --> R
  R --> A["Durable ACK"]
  A --> S
  E -->|"Timeout / Disconnect"| Q
  W -->|"Timeout / Disconnect"| Q
```

## 3. Unequal-Speed Illustration (WS-G1 Target)
For a 12 MB file (twelve 1 MB chunks), Ethernet `8 MB/s`, hotspot `1 MB/s`:
- Fixed 8/4 split: `4.00 s`
- Ethernet only: `1.50 s`
- Naive pull: `2.00 s`
- **Tail-aware allocation (11 Ethernet, 1 hotspot): `1.375 s`**

## 4. Invariants
- Single scheduler actor owns logical chunk state; workers own transient attempts identified by `(transfer_id, entry_id, chunk_index, lease_generation)`.
- Global `64 MiB` buffer budget and receiver credits apply across all attempts including retries/hedges.
- Late valid ACKs commit idempotently; corrupt duplicates are rejected.
