# NexFuse — Architecture Decision Records (ADR)

All decisions below are **Accepted** as the Windows 11 x86-64 LAN MVP baseline (2026-12-20).

| ADR | Title | Decision | Rationale |
|---|---|---|---|
| [ADR-001](ADR-001-workspace-and-hexagonal-architecture.md) | Workspace & Hexagonal Architecture | 7-crate Modular Monolith (`nexfuse-core` … `nexfuse-cli`) | Avoids crate bloat while keeping OS adapters isolated |
| [ADR-002](ADR-002-transport-and-integrity.md) | Transport & Integrity | TCP + `rustls` + BLAKE3 on port `45870` | Mature, audited, Windows-first; QUIC evaluated later |
| [ADR-003](ADR-003-chunking-and-buffering.md) | Chunking & Buffer Budget | `4 MiB` chunks, `64 KiB` small-file threshold, `1 MiB` batch, `4` in-flight/path, `64 MiB` budget | Stable resume boundaries + bounded RAM |
| [ADR-004](ADR-004-sqlite-rusqlite.md) | Persistence Engine | SQLite via `rusqlite` (bundled) | Zero external DB, simple sync blocking transactions, matches §41/§44/§53 |
| [ADR-005](ADR-005-scheduling-and-work-stealing.md) | Scheduling & Work Stealing | FIFO baseline → adaptive byte-based DRR + tail-aware pull | Measurable baseline before complexity; prevents slow-path tail lag |
| [ADR-006](ADR-006-bilateral-network-consent.md) | Bilateral Consent & Smart Auto | Smart Auto default; both endpoints govern own adapters; deny metered by default | Prevents unexpected cellular costs and unilateral adapter changes |
| [ADR-007](ADR-007-durable-flush-and-safe-writes.md) | Flush-Before-Commit & Safe Writes | `sync_data()` before `rusqlite` commit; relative path & reparse guards | Prevents false progress and path traversal escapes |
