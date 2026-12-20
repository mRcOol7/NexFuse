# NexFuse — Benchmark Results

**Status:** Phase 1 loopback (`127.0.0.1`) single-path functional runs complete. **No physical two-device multipath benchmarks have been run yet.**  
**Rule:** Keep loopback/simulated results strictly separated from physical hardware measurements.

## 1. Loopback / Single-Machine Functional Runs (Phase 1 — `127.0.0.1:45870`, TLS + BLAKE3)
*(Single-machine functional verification only — NOT a LAN or multipath benchmark.)*

| Date | Test Type | Dataset | Chunk Size | Elapsed | Goodput | Peak Memory | Hash Verified | Notes |
|---|---|---|---|---|---|---|---|---|
| 2026-12-20 | Loopback 2-process (`nexfuse.exe`) | `1.00 GiB` (`1,073,741,824` B) | `4 MiB` | `11.213 s` transfer (`11.784 s` wall incl. startup/pre-hash) | `~91.32 MiB/s` transfer (`102.68 MiB/s` chunk stream; `86.90 MiB/s` wall) | Not captured (handle closed before query) | **Yes** — `203afb47652afcd7fc472a9be2a1239831a3da1071904d24ac33dde8cfcc4c4a` | Pinned SHA-256 TLS (`aws-lc-rs`), atomic rename, zero leftover `.nexfuse.part`, temp files cleaned up |
| 2026-12-20 | Loopback `cargo test` | Empty, 1 KB, 1 MB, 4 MiB, 10 MB, 100 MB | `4 MiB` | Passed | Functional test | Bounded single `4 MiB` buffer | **Yes** | 12/12 integration tests passed |

## 2. Physical Two-Device Multipath Benchmarks (Phase 3 PoC Target)
**Experimental Target:** Evaluate whether combined Ethernet + Wi-Fi achieves ≥20% higher goodput than the fastest individual path on identical datasets with TLS enabled. **Status: Not Run** (Ethernet currently disconnected).

| Date | Topology | Mode | Dataset | Run 1 | Run 2 | Run 3 | Median | NIC Egress Verified | Hash Match |
|---|---|---|---|---|---|---|---|---|---|
| — | Ethernet only | Single | — | — | — | — | — | — | — |
| — | Wi-Fi only | Single | — | — | — | — | — | — | — |
| — | Ethernet + Wi-Fi | Smart Auto / Turbo | — | — | — | — | — | — | — |
