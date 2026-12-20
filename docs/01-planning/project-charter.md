# NexFuse — Project Charter

**Version:** 1.0  
**Date:** 2026-12-20  
**Status:** Baseline Approved for Phase 0–1 Execution  

## 1. Purpose & Vision
NexFuse is an offline-first, Rust-powered file transfer and migration application designed for gamers, developers, video editors, and IT users. It combines local peer discovery, authenticated TLS transport, persistent chunk-level resume, incremental copying, and **application-level multipath bandwidth aggregation**—transferring chunks of a single file concurrently over independent Ethernet, Wi-Fi, hotspot, and USB-tethered paths.

**Tagline:** *Connect more. Transfer faster.*

## 2. Strategic Objectives
1. Prove reliable, integrity-verified single-path file streaming on Windows 11 x86-64 (Phase 1).
2. Prove independent interface-bound multipath transfers on physical devices with measurable aggregate throughput improvement (experimental target: ≥20% over fastest single path on independent paths).
3. Deliver persistent durable resume, recursive directory transfers, smart storage preflight, and integrated network connection management.
4. Keep mandatory software and infrastructure costs at **₹0** with zero internet dependency for LAN functionality.

## 3. Scope Boundaries

| In Scope (MVP — Windows 11 x86-64) | Out of Scope (Deferred / Non-Goals) |
|---|---|
| LAN-only offline transfers (`45870` default port) | Mandatory cloud accounts, hosted relays, telemetry |
| Single-file multipath chunk striping (TCP + `rustls`) | OS-wide internet bonding VPN / virtual NIC driver |
| Discovery, authenticated pairing, bilateral consent | Unapproved cellular/metered internet usage |
| 4 MiB chunks, 64 KiB small-file batching, `rusqlite` resume | Bypassing DRM, OS permissions, or firewalls |
| Smart Storage preflight & safe staging writes | Payment processing or paid SaaS dependencies |
| Headless Rust CLI first; Tauri 2 + React + TS UI in Phase 6 | Full UI before multipath PoC passes |

## 4. Confirmed Technical Baseline
- **Architecture:** Modular Monolith + Hexagonal Architecture (7-crate Cargo workspace)
- **Language / Runtime:** Rust stable + Tokio
- **Transport / Crypto / Integrity:** TCP + `rustls`, BLAKE3
- **Persistence:** SQLite via `rusqlite` (bundled)
- **Chunking / Buffers:** 4 MiB chunks, 64 KiB small-file threshold, 1 MiB max batch, 4 in-flight/path, 64 MiB global payload budget
- **Scheduling / Modes:** FIFO baseline → adaptive byte-based DRR; **Smart Auto** default
- **Desktop (Phase 6):** Tauri 2 + React + TypeScript

## 5. Governance & Lifecycle
Follows a risk-driven **Hybrid Agile–Spiral SDLC with DevSecOps**:
- Spiral cycles resolve high-risk networking, routing, and durability unknowns before UI expansion.
- Agile iterations deliver small, testable increments backed by Git checkpoints.
- DevSecOps enforces formatting, `clippy`, automated tests, threat modeling, and zero hardcoded secrets.
- Owner approves scope expansions, any paid service or hardware spend, security exceptions, and public releases.

## 6. Success Criteria
- Zero silent data corruption (BLAKE3 verified before final publish).
- Bounded memory independent of file size.
- Zero unauthorized writes outside approved destination.
- Reproducible benchmark evidence before publishing speed claims.
- ₹0 mandatory recurring infrastructure cost for LAN MVP.
