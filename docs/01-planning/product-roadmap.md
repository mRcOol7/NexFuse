# NexFuse — Product Roadmap

**Date:** 2026-12-20  
**Policy:** No fixed calendar promises; progress is gated on verified exit criteria.

```mermaid
flowchart LR
  P0["Phase 0: Env & Workspace"] --> P1["Phase 1: Single-Path CLI"]
  P1 --> P2["Phase 2: Chunks & TLS Protocol"]
  P2 --> P3["Phase 3: Dual-Path PoC"]
  P3 --> P4["Phase 4: DRR & Failover"]
  P4 --> P5["Phase 5: Resume & Recursive FS"]
  P5 --> P6["Phase 6: Tauri 2 Desktop UI"]
  P6 --> P7["Phase 7: Migration & Release"]
  P7 --> P8["Phase 8: Cross-Platform"]
  P8 --> P9["Phase 9: Optional Remote Relay"]
```

| Phase | Priority | Deliverable | Exit Criterion | Status |
|---|---|---|---|---|
| 0 | P0 | Toolchain audit, 7-crate Cargo workspace, fmt/clippy/test, Git checkpoint | Workspace builds and passes checks | In Progress |
| 1 | P0 | CLI single-path send/receive, TLS, approval, 4 MiB chunks, BLAKE3, storage preflight | Small/medium/large tests pass with exact hash & bounded memory | Planned |
| 2 | P0 | Versioned wire protocol, manifest paging, staging files, authenticated session framing | Protocol integration & adversarial bounds tests pass | Planned |
| 3 | P0 | Simultaneous bound Wi-Fi + Ethernet transfers (PoC) | Traffic proven on both interfaces; honest throughput report vs. single path | Planned |
| 4 | P0/P1 | Adaptive byte-based DRR, tail-aware dispatch, failover, path discovery, metered limits | WS-G1–WS-G4 pass; graceful failover without corruption | Planned |
| 5 | P0 | `rusqlite` durable resume, recursive directory tree, incremental copy, security tests | Crash recovery, traversal/reparse tests, conflict policies pass | Planned |
| 6 | P0/P1 | Tauri 2 + React + TS UI, pairing, network manager, storage picker, diagnostics | Accessible UI wired to real native core | Planned |
| 7 | P1/P2 | Game/dev migration presets, NSIS/MSI installer, benchmark report | Clean-machine install & published verified benchmarks | Planned |
| 8 | P1–P3 | Linux, macOS, Android, Raspberry Pi/NAS, iOS, browser companion | Per-platform compatibility matrix evidence | Deferred |
| 9 | P3 | Optional remote internet bonding / NAT traversal / relay (explicit cost consent) | Approved cost model, quotas, and opt-in design | Deferred |
