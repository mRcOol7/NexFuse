# NexFuse — Test Cases

All tests start as `Not Run`. Status is updated only after executing the test and recording evidence.

| Test ID | Type | Scenario | Expected Result | Status |
|---|---|---|---|---|
| T-01 | Physical | Offline discovery & manual IP:`45870` | Two devices establish session without internet | Not Run |
| T-02 | Integration | Reject untrusted identity / wrong TLS fingerprint / rogue `PATH_JOIN` | Connection rejected; 0 payload bytes accepted | **Pass (Loopback)** — `rejects_wrong_tls_fingerprint`, `multipath_rejects_unauthorized_path_join` |
| T-03 | Unit/Loopback | Empty, 1 KB, 1 MB, 4 MiB, 10 MB, 100 MB, 1 GiB, corrupt chunk | Exact BLAKE3 match on valid; corrupt rejected & cleaned | **Pass (Loopback)** — `single_path.rs` + 1 GiB CLI (`12.58`/`13.57 MiB` RAM) |
| T-04 | Physical | Single-path vs. concurrent Wi-Fi + Ethernet | Traffic proven on both NICs; median throughput logged | **Not Run** (Ethernet disconnected; 2nd laptop unavailable) |
| T-05 | Physical/Sim | Disconnect one path mid-transfer | Unfinished chunks reassigned; exact final hash | **Pass (Simulated)** — Scenario E & `multipath_throttled_unequal_paths_and_failover`; Physical **Not Run** |
| T-06 | Integration/Physical | Kill & restart endpoints mid-transfer | Durable ACKed chunks not resent; exact final hash | Not Run |
| T-07 | Unit/Physical | Metered/unknown route default policy | Denied unless explicitly opted in | Not Run |
| T-08 | Integration | Duplicate, rename, skip, explicit replace | No silent overwrite or unintended deletion | Not Run |
| T-09 | Physical | Blocked port / unreachable peer / permission denied | Actionable error; firewall never disabled | Not Run |
| T-10 | Loopback/Physical | Memory bound on large transfer | RSS stays bounded; payload buffer ≤ `64 MiB` | Not Run |
| T-11 | Unit | Protocol version & capability negotiation | Unknown major version cleanly rejected | Not Run |
| T-12 | UI (Phase 6) | Keyboard nav, focus, contrast, screen reader labels | Basic accessibility checks pass | Not Run |
| ST-T1 | Unit | Reject `..`, absolute, UNC, `CON`, ADS `:`, trailing dot | All unsafe paths rejected before write | **Pass (Unit)** — `rejects_unsafe_relative_paths` |
| ST-T2 | Integration | Insufficient space preflight (simulated) | Offer rejected; clear required vs. available error | **Pass (Loopback)** — `rejects_insufficient_storage_simulation` |
| WS-T1 | Simulation | 12 MB unequal-path tail-aware schedule (`WS-G1`) | Reproduces 11/1 split (`1.375 s` ideal) & Scenarios B–G | **Pass (Simulated)** — `nexfuse-turbo` 6/6 tests |
