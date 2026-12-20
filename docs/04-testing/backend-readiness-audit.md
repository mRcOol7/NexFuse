# NexFuse — Backend Readiness Audit (Phase 5.14)

**Audit Date:** 2026-12-20  
**Audited Baseline:** `65557b2` (with Phases 5.11–5.14 in progress)  
**Policy:** Classify strictly by **production code paths and verified evidence** — never count isolated helper modules as completed end-to-end features.

| # | Module / Capability | Req IDs | Classification | Production Code Reference | Test / Evidence Reference | Remaining Gaps |
|---|---|---|---|---|---|---|
| 1 | Single-path transfer | FR-02, FR-03, NFR-01 | **Implemented and verified** | `nexfuse-transfer/src/single_path.rs` | `tests/single_path.rs` (12/12 w/ `test-hooks`), 1 GiB CLI (`9.707s`, `12.58`/`13.57 MiB` RAM) | Physical 2-laptop LAN test pending |
| 2 | Multipath transfer (single file) | FR-04, WS-01–05 | **Implemented and verified (loopback)** | `nexfuse-transfer/src/multipath.rs` | `tests/multipath.rs` (3/3), 1 GiB `2x --path-map` (`5.747s`), 5 GiB running | Physical 2-NIC egress proof pending |
| 3 | Recursive folder transfer | FR-03, FS-G1 | **Implemented and verified (single-stream)** | `nexfuse-transfer/src/folder.rs` | `tests/folder.rs` (100 small + Unicode Gujarati/Hindi + 50-level + 5 MiB chunked) | **Gap:** Not yet wired to `MultipathWorkerSpec` / `ChunkScheduler` |
| 4 | Streaming manifests | FR-03 | **Implemented and verified** | `nexfuse-storage/src/manifest.rs` | `scan_tree_into_journal` + `load_manifest_page` (1,000/page) | Multi-root CLI syntax pending |
| 5 | Small-file batching | FS-G3 | **Implemented and verified** | `nexfuse-storage/src/manifest.rs`, `folder.rs` | `SmallFileBatch` used live on wire in `tests/folder.rs` (`<= 64 KiB`, `<= 1 MiB`) | Adaptive compression (Zstd) deferred |
| 6 | DRR scheduling | §50 | **Partially implemented** | `nexfuse-turbo/src/scheduler.rs` | `ChunkScheduler` uses shared pull queue + `TailAware`; DRR byte-quanta queues not yet wired | Add multi-queue byte-based DRR |
| 7 | Tail-aware scheduling | WS-01–05 | **Implemented and verified** | `nexfuse-turbo/src/scheduler.rs` | Scenarios A (`1.375s`) & B (`1.001s`) exact; wired in `multipath.rs` | Not yet wired in `folder.rs` |
| 8 | Dynamic work reassignment | FR-05, WS-04 | **Implemented and verified (simulated)** | `nexfuse-turbo/src/scheduler.rs`, `multipath.rs` | `multipath_throttled_unequal_paths_and_failover`, Scenarios E/F/G | Physical unplug failover pending |
| 9 | Persistent recovery (`rusqlite`) | FR-06, ST-07 | **Partially implemented** | `nexfuse-storage/src/journal.rs` | `tests/recovery_e2e.rs` (`10%`, `50%`, `90%`, `99%` reopen + reconcile) | Wire automatic live CLI `transfers resume` across killed PIDs |
| 10 | Live pause/resume/cancel | §52 | **Partially implemented** | `nexfuse-storage/src/journal.rs`, `nexfuse-cli/src/main.rs` | `transfers pause/cancel/list/show/history` CLI verified | Live in-flight network pause/resume control signal pending |
| 11 | Storage preflight | ST-01–04 | **Implemented and verified** | `nexfuse-storage/src/lib.rs` | `capacity_check_enforces_margin`, `rejects_insufficient_storage_simulation` | FAT32 4 GiB per-file limit warning pending |
| 12 | Disk-full recovery | ST-06 | **Partially implemented** | `nexfuse-storage/src/lib.rs`, `single_path.rs` | Preflight rejection verified | Mid-transfer pause-on-ENOSPC loop pending |
| 13 | External-drive recovery | ST-07 | **Partially implemented** | `nexfuse-storage/src/journal.rs` | `reconcile_entry` resets missing staging file safely | Volume-ID verification on reconnect pending |
| 14 | TLS authentication | FR-02, NFR-07 | **Implemented and verified** | `nexfuse-transfer/src/tls.rs` | `rustls` (`aws-lc-rs`) + constant-time SHA-256 pinning; `rejects_wrong_tls_fingerprint` | Mutual TLS (client certs) optional later |
| 15 | DPAPI private key protection | NM-09, DP-02 | **Implemented and verified** | `nexfuse-transfer/src/identity.rs` | `dpapi_identity_persists_and_fails_closed_on_corruption`, legacy migration test | Wire `DeviceIdentity` directly into CLI listener default |
| 16 | Trusted device persistence | DP-07 | **Partially implemented** | `nexfuse-transfer/src/identity.rs`, `journal.rs` | `verify_trusted_peer` + `transfer_sessions.revoked` check | Dedicated `trusted_peers` CLI management pending |
| 17 | Network adapter management | NM-01 | **Implemented and verified (Windows)** | `nexfuse-platform/src/lib.rs`, `nexfuse-network/src/lib.rs` | `nexfuse.exe adapters` (`GetAdaptersAddresses` — 5 real adapters detected) | Non-Windows backends planned (P1–P3) |
| 18 | Independent endpoint mapping | NM-05, NM-06 | **Implemented and verified (loopback)** | `nexfuse-transfer/src/multipath.rs`, `nexfuse-cli/src/main.rs` | `--path-map SRC[%IFINDEX]=DST[:PORT]` + `IP_UNICAST_IF` / `IPV6_UNICAST_IF` | Physical 2-subnet test pending |
| 19 | Smart Auto network selection | §46 | **Implemented and verified (unit)** | `nexfuse-network/src/selector.rs` | 4/4 `nexfuse-network` tests (`SmartAuto`/`Turbo`/`Eco`/`Failover`/`Manual`) | Wire directly into CLI auto-discovery |
| 20 | Metered connection consent | FR-07, NM-07 | **Implemented and verified (unit)** | `nexfuse-network/src/selector.rs` | `denies_metered_tether_without_explicit_consent` | WinRT `NetworkCostType` API (P1) |
| 21 | Automatic device discovery | DP-01 | **Not implemented** | — | Manual IP:`45870` currently used | Implement mDNS-SD + bounded UDP fallback |
| 22 | Secure pairing (SAS code) | DP-03 | **Not implemented** | — | Out-of-band SHA-256 fingerprint pinning currently used | Implement interactive SAS pairing handshake |
| 23 | In-app Wi-Fi management backend | NM-02–04, NM-08 | **Not implemented** | — | Read-only `GetAdaptersAddresses` only | Windows Native Wi-Fi (`WlanScan`/`WlanConnect`) pending |
| 24 | Physical network failover | FR-05 | **Blocked by physical hardware** | `nexfuse-transfer/src/multipath.rs` | Simulated failover passes; Ethernet disconnected | Run `physical-test-kit/` on 2 laptops |
| 25 | File & directory integrity verification | NFR-01 | **Implemented and verified** | `nexfuse-storage/src/lib.rs`, `folder.rs`, `single_path.rs` | Per-chunk + whole-file BLAKE3 verified on single, multipath, and folder transfers | — |

## Summary Count
- **Implemented and verified (core / loopback):** 10
- **Partially implemented:** 7
- **Not implemented:** 3 (mDNS discovery, SAS pairing, Windows Native Wi-Fi connect/scan)
- **Blocked by physical hardware:** 1 (physical network failover / multi-NIC PoC)
- **Deferred P1/P2/P3:** WinRT metered query, Zstd compression, speculative hedging, Tauri 2 desktop UI.
