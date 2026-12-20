# NexFuse — Risk Register

**Date:** 2026-12-20  
**Severity Scale:** Low / Medium / High / Critical

| ID | Risk | Likelihood | Impact | Severity | Mitigation | Verification Gate |
|---|---|---|---|---|---|---|
| R-01 | OS routes both bound sockets through one interface | Medium | High | High | Bind source IP + `IP_UNICAST_IF`/`IPV6_UNICAST_IF`; verify egress counters & packet captures | NM-G3, NM-G4, FS-G5 |
| R-02 | Shared radio/router/disk bottleneck eliminates multipath gain | High | High | High | Compare isolated vs. combined runs on identical datasets; report negative results honestly | T-04, WS-G9 |
| R-03 | Crash between data write, flush, and SQLite commit corrupts resume | Medium | High | High | Flush staged data before committing receipt; reconcile/rehash on restart; fault injection | T-06, FS-G7 |
| R-04 | Peer impersonation, MITM, or unauthorized path injection | Low | Critical | Critical | Authenticated pairing (transcript-bound code), `rustls` peer pinning, session-bound path joins | T-02, DP-G2, DP-G4 |
| R-05 | Path traversal, symlink/junction escapes, disk exhaustion | Medium | Critical | Critical | Strict relative path validation, handle-relative/no-follow writes, capacity preflight & quotas | ST-G2, ST-G6, FS-G9 |
| R-06 | Unintended mobile/metered data charges | Low | High | High | Default deny metered/unknown-cost paths; explicit per-session opt-in & byte caps | T-07, NM-G6, WS-G10 |
| R-07 | Hotspot client isolation / overlapping subnets / firewall blocks | High | Medium | Medium | Diagnostics probe per pair; actionable error messages; never disable firewall globally | DP-G3, T-09 |
| R-08 | Scope creep into full UI or paid infrastructure before PoC | Medium | Medium | Medium | Strict Phase 0–3 gates; CLI-first; owner approval for paid spend or scope changes | Sprint Review |
| R-09 | Duplicate chunk writes or stale lease race in work stealing | Medium | High | High | Unique lease generation, isolated staging for hedges, single commit arbiter, idempotent ACKs | WS-G5, WS-G6 |
| R-10 | OS compatibility or public signing restrictions | Medium | High | High | Runtime capability detection, graceful single-path fallback, free signing eligibility review | Section 25 |
| R-11 | Source file modified or locked during transfer | Medium | Medium | Medium | Detect size/mtime/hash drift; invalidate affected state; explicit retry/skip outcomes | FS-G8 |
| R-12 | Wi-Fi credentials leaked in logs, SQLite, or frontend state | Low | Critical | Critical | Delegate to OS-managed profiles; redact secrets in tracing/errors; security audit tests | NM-G6, DP-G8 |

## Risk Review Cadence
Reviewed at the end of every phase gate and sprint iteration. New risks discovered during physical hardware tests must be logged here with mitigation and verification test IDs before closing the phase.
