# NexFuse — Test Cases

All tests start as `Not Run`. Status is updated only after executing the test and recording evidence.

| Test ID | Type | Scenario | Expected Result | Status |
|---|---|---|---|---|
| T-01 | Physical | Offline discovery & manual IP:`45870` | Two devices establish session without internet | Not Run |
| T-02 | Integration | Reject untrusted identity / invalid session / replay | Connection rejected; 0 payload bytes accepted | Not Run |
| T-03 | Unit/Loopback | Empty file, small file (<64 KiB), medium (4–12 MiB), large (>64 MiB), corrupt hash | Exact BLAKE3 match on valid; corrupt never published | Not Run |
| T-04 | Physical | Single-path vs. concurrent Wi-Fi + Ethernet | Traffic proven on both NICs; median throughput logged | Not Run |
| T-05 | Physical | Disconnect one path mid-transfer | Unfinished chunks reassigned; exact final hash | Not Run |
| T-06 | Integration/Physical | Kill & restart endpoints mid-transfer | Durable ACKed chunks not resent; exact final hash | Not Run |
| T-07 | Unit/Physical | Metered/unknown route default policy | Denied unless explicitly opted in | Not Run |
| T-08 | Integration | Duplicate, rename, skip, explicit replace | No silent overwrite or unintended deletion | Not Run |
| T-09 | Physical | Blocked port / unreachable peer / permission denied | Actionable error; firewall never disabled | Not Run |
| T-10 | Loopback/Physical | Memory bound on large transfer | RSS stays bounded; payload buffer ≤ `64 MiB` | Not Run |
| T-11 | Unit | Protocol version & capability negotiation | Unknown major version cleanly rejected | Not Run |
| T-12 | UI (Phase 6) | Keyboard nav, focus, contrast, screen reader labels | Basic accessibility checks pass | Not Run |
| ST-T1 | Unit | Reject `..`, absolute, UNC, `CON`, ADS `:`, trailing dot | All unsafe paths rejected before write | Not Run |
| ST-T2 | Integration | Insufficient space preflight | Offer rejected; clear required vs. available error | Not Run |
| WS-T1 | Simulation | 12 MB unequal-path tail-aware schedule (`WS-G1`) | Reproduces 11/1 split (`1.375 s` ideal) | Not Run |
