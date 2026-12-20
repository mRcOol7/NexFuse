# NexFuse — Discovery & Pairing Security Review

**Date:** 2026-12-20  
**Scope:** `crates/nexfuse-transfer/src/discovery.rs`, `pairing.rs`, `identity.rs`, `tls.rs`.

## 1. Decision: UDP Multicast vs. mDNS/DNS-SD
- **Implemented:** Bounded UDP multicast (`239.255.77.70:45871`, `MAX_BEACON_BYTES = 2048`) via pure `tokio::net::UdpSocket`.
- **Rationale:** Zero external crate dependencies, minimal attack surface, trivial visibility control (`Everyone` / `Trusted` / `Invisible`), TTL expiry, and identity deduplication keyed by `device_id`.
- **Tradeoff:** Some enterprise/managed Wi-Fi routers and Windows Firewall profiles block multicast; manual IP:`45870` fallback remains supported. Adding `mdns-sd` for macOS/iOS Bonjour interoperability remains a P1 enhancement.

## 2. Security Analysis of Current 6-Digit SAS Pairing (`pairing.rs`)
- **What is protected:**
  - Symmetric transcript-bound BLAKE3 derivation over sorted `(fp_a, nonce_a)` and `(fp_b, nonce_b)`.
  - 6-digit code is **never** used as an encryption key — encryption comes exclusively from TLS 1.3 (`rustls` / `aws-lc-rs`).
  - Session timeout (`expires_at`), explicit cancellation, 3-attempt rate limiting, constant-time code comparison (`constant_time_eq`).
  - Trusted devices persisted in SQLite (`trusted_devices`) with revocation, blocking, and changed-fingerprint rejection.
  - Private keys stored **only** in DPAPI-protected `device_key.dpapi` (never plaintext SQLite, fails closed on corruption).
- **Honest Remaining Limitation (Adaptive Nonce Selection):**
  - The current `derive_sas_code` computes the code directly from `(fp, nonce)` without a **commitment-reveal** round before nonces are exchanged. An active MITM who sees peer A's nonce before sending nonce B could theoretically try candidate nonces until finding a colliding 6-digit code (~$10^6$ tries, feasible offline in milliseconds).
  - **Required hardening before public untrusted-LAN release:** Add a SHA-256/BLAKE3 **commitment round** (`COMMIT(nonce_a)` → `nonce_b` → `REVEAL(nonce_a)`) or replace with a reviewed PAKE/SPAKE2+ crate so neither party can adaptively pick its nonce after seeing the other's.

## 3. Additional Checked Controls
- Discovery beacons carry zero secrets, keys, passwords, file lists, or session tokens.
- `PATH_JOIN` enforces constant-time session token comparison and bounded `ReplayGuard` nonce rejection.
- Physical cross-device LAN discovery and pairing remain **NOT RUN** until a second device is available.
