# NexFuse — Sprint Backlog

**Iteration Length:** 1 week (adjustable)  
**Active Focus:** Step 1–2 Baseline → Phase 0 → Phase 1

## Sprint 0 — Specification, Documentation & Phase 0 Setup
| ID | Priority | Task | Status |
|---|---|---|---|
| SB-001 | P0 | Refine `NexFuse.md` and lock 20 confirmed technical decisions | Done |
| SB-002 | P0 | Create complete SDLC `docs/` repository with Mermaid diagrams & ADRs | In Progress |
| SB-003 | P0 | Audit local Windows environment (Rust, Cargo, Git, Build Tools, Node, disk, RAM, NICs) | Pending |
| SB-004 | P0 | Initialize 7-crate Cargo workspace (`nexfuse-core` … `nexfuse-cli`) | Pending |
| SB-005 | P0 | Configure `rustfmt`, `clippy`, baseline tests, and initial Git checkpoint | Pending |

## Sprint 1 — Phase 1 Single-Path Transfer Engine (CLI)
| ID | Priority | Task | Status |
|---|---|---|---|
| SB-101 | P0 | Implement `nexfuse-core` types, config (`45870`, `4 MiB`), errors, BLAKE3 helpers | Pending |
| SB-102 | P0 | Implement `nexfuse-storage` destination validation, space preflight, safe temp file staging | Pending |
| SB-103 | P0 | Implement `nexfuse-transfer` single-path TCP + `rustls` sender/receiver & explicit approval | Pending |
| SB-104 | P0 | Implement `nexfuse-cli` `send` / `receive` / `env` commands with progress & speed reporting | Pending |
| SB-105 | P0 | Unit & integration tests (small, medium, large files, corruption, approval reject, space check) | Pending |
| SB-106 | P0 | Update `docs/progress.md`, benchmark log, and create Phase 1 Git checkpoint | Pending |

## Upcoming Backlog (Phase 2–3 PoC)
| ID | Priority | Task | Status |
|---|---|---|---|
| SB-201 | P0 | Formal binary framing & versioned control/data messages | Backlog |
| SB-202 | P0 | Windows adapter binding (`IP_UNICAST_IF` / `IPV6_UNICAST_IF`) spike in `nexfuse-network` | Backlog |
| SB-203 | P0 | Dual-path authenticated session join & shared pull chunk scheduler | Backlog |
| SB-204 | P0 | Tail-aware allocation simulator (`WS-G1` 12 MB example) | Backlog |
| SB-205 | P0 | Physical Wi-Fi + Ethernet two-laptop benchmark & failover trial | Backlog |
