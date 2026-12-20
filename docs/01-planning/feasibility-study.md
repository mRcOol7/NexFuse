# NexFuse — Feasibility Study

**Date:** 2026-12-20  
**Status:** Active (updated after Phase 0 environment audit)

## 1. Technical Feasibility
| Domain | Assessment | Rationale / Constraints |
|---|---|---|
| Single-path streaming (TCP + TLS + BLAKE3) | High | Mature Rust crates (`tokio`, `rustls`, `blake3`) with bounded streaming I/O. |
| Application-level multipath on Windows | Medium–High | Feasible via source-address binding + `IP_UNICAST_IF` / `IPV6_UNICAST_IF`. Must verify actual egress on real hardware; shared radios or subnets prevent gain. |
| Integrated Wi-Fi connection manager | Medium | Windows Native Wi-Fi API (`windows-rs`) supports enumerate/scan/connect/disconnect, subject to OS location permission and hardware limits (one SSID per conventional Wi-Fi NIC). |
| Durable crash-safe resume | High | `rusqlite` WAL + explicit file flush before committing chunk receipts + reconciliation on restart. |
| Cross-platform extensibility | High | Hexagonal ports in `nexfuse-core` and OS adapters in `nexfuse-platform`. Mobile background/multipath limits documented honestly. |

## 2. Economic Feasibility (Zero-Cost Policy)
- **Software & tooling:** ₹0 (Rust, Cargo, Tokio, `rustls`, BLAKE3, `rusqlite`, Tauri 2, React, TypeScript, Git).
- **LAN infrastructure:** ₹0 (local peer-to-peer; no cloud relay or hosted DB).
- **Optional future hardware (not approved/purchased):** Cat6 cable (₹150–300), USB Wi-Fi/GbE adapters (₹400–1,500) only if existing adapters cannot provide independent paths.
- **Public signing (later):** Evaluate SignPath Foundation or Store signing before any paid OV/EV certificate.

## 3. Operational & Schedule Feasibility
- Incremental CLI-first approach minimizes rework by validating networking and storage durability before investing in desktop UI.
- All performance claims (including the **20% experimental multipath improvement target**) are gated on repeatable physical two-device tests, not assumptions.

## 4. Key Go / No-Go Gates
1. **Phase 0:** Toolchain ready, Cargo workspace compiles cleanly, baseline environment recorded.
2. **Phase 1:** CLI single-path transfer passes integrity, destination safety, and memory-bound tests.
3. **Phase 3 (PoC):** Simultaneous Wi-Fi + Ethernet transfers verify traffic on both physical adapters and measure aggregate vs. single-path throughput.
