# NexFuse — Test Plan

**Date:** 2026-12-20  
**Policy:** Never fabricate test results. Clearly distinguish **Simulated / Loopback** tests from **Physical-Device** tests.

## 1. Testing Pyramid
1. **Unit & property tests (`cargo test`):** Path validation, checked arithmetic, BLAKE3 chunking, config bounds, scheduler determinism (`WS-G1`).
2. **Loopback integration tests:** End-to-end sender ↔ receiver over `127.0.0.1` with TLS, approval/rejection, temp staging, small/medium/large files, corrupt chunk detection, insufficient space.
3. **Physical two-device LAN tests (Phase 3+):** Real Windows 11 Ethernet + Wi-Fi (+ hotspot/USB tether if available), adapter egress counters, unplug failover, process kill & restart recovery.
4. **Security & fuzz tests:** Traversal/reparse escapes, oversized frames, malformed manifests, replay rejection, secret redaction.
5. **Performance regression:** Median of ≥3 comparable runs; report negative results honestly.

## 2. Release-Blocking Criteria
- Zero failing P0 unit, integration, or security tests.
- Zero unauthorized writes or corrupt published files.
- Verified bounded memory independent of file size.
- Measured aggregate evidence required before claiming any speed improvement.
