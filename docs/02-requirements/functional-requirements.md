# NexFuse — Functional Requirements

All requirements preserve their canonical IDs from [NexFuse.md](../../NexFuse.md). Status is `Planned` until backed by passing tests.

## Core Transfer (`FR`)
| ID | Requirement | Priority | Acceptance Summary |
|---|---|---|---|
| FR-01 | Discover peers on LAN or connect by manual IP/port | P0 | Two reachable devices establish a session offline |
| FR-02 | Authenticated encrypted transfer (TCP + `rustls`) | P0 | Untrusted peer cannot initiate an accepted transfer |
| FR-03 | Stream files and recursive folders preserving hierarchy | P0 | Relative paths and bytes match approved manifest |
| FR-04 | Concurrent independent paths for one file | P0 | Two verified bound sockets transfer chunks simultaneously |
| FR-05 | Automatic failover on path loss | P0 | Unfinished chunks reassigned without corruption |
| FR-06 | Persistent chunk-level resume (`rusqlite`) | P1/P0* | Restart endpoints; durable verified chunks not resent |
| FR-07 | Metered/cellular consent | P0 | Denied by default; explicit per-session opt-in & caps |
| FR-08 | Incremental copy & conflict policy | P1 | Verified duplicates skipped; overwrite needs approval |
| FR-09 | Game & developer migration profiles | P2 | Preview exclusions (e.g., `node_modules`, `build`) |
| FR-10 | Diagnostics (paths, throughput, firewall/route hints) | P1 | Actionable errors without secrets in logs |

*Durable receipt design (`ST-07`, §52) is implemented as P0 infrastructure in Phase 5.

## Integrated Network Manager (`NM`)
| ID | Requirement | Priority |
|---|---|---|
| NM-01 | Enumerate physical/logical adapters, stable IDs, type, IPs, link status; hotplug refresh | P0 |
| NM-02 | Scan nearby Wi-Fi per adapter (SSID, signal, security, permissions) | P0 |
| NM-03 | Connect/disconnect selected adapter from app via OS APIs | P0 |
| NM-04 | Concurrent SSID assignment across distinct Wi-Fi adapters | P0 |
| NM-05 | Probe and validate paths to authenticated receiver | P0 |
| NM-06 | Aggregate eligible bound paths and verify interface counters | P0 |
| NM-07 | Cost/privacy controls: deny metered/unknown paths by default | P0 |
| NM-08 | Snapshot & restore app-managed connections safely | P0 |
| NM-09 | Secure credentials via OS-managed profiles; zero plaintext secrets | P0 |
| NM-10 | Capability-aware fallback to eligible single path | P0 |

## Smart Storage & Destination Manager (`ST`)
| ID | Requirement | Priority |
|---|---|---|
| ST-01 | Enumerate receiver volumes (capacity, free, FS, removable/read-only) | P0 |
| ST-02 | Select existing folder or explicitly create new folder | P0 |
| ST-03 | Checked-arithmetic space validation with staging & safety headroom | P0 |
| ST-04 | Preflight write permissions, FAT32 limits, invalid names, collisions, path limits | P0 |
| ST-05 | Conflict policy: skip verified identical, rename, or explicit replace | P0 |
| ST-06 | Monitor capacity/write failures mid-transfer; safe pause | P0 |
| ST-07 | Persist chunk receipts; revalidate destination/manifest on resume | P0 |
| ST-08 | Verify integrity before finalizing; keep incomplete data marked | P0 |
| ST-09 | Recommend eligible drives (receiver approves) | P1 |
| ST-10 | Optional space reservation accounting for concurrent transfers | P1 |
| ST-11 | Verified duplicate detection (never assume name+size = identical) | P1 |
| ST-12 | Multi-drive placement, game library detection, disk benchmarking | P2 |

## Discovery & Secure Pairing (`DP`)
| ID | Requirement | Priority |
|---|---|---|
| DP-01 | mDNS/DNS-SD discovery per approved interface + bounded UDP fallback | P0 |
| DP-02 | Persistent cryptographic device identity (OS-protected private key) | P0 |
| DP-03 | Authenticated key exchange with transcript-bound SAS code confirmation | P0 |
| DP-04 | Manual IP/port connection with identical auth & consent | P0 |
| DP-05 | Merge interface candidates only after cryptographic identity proof | P0 |
| DP-06 | Receiver approves manifest, destination & storage preflight before payload | P0 |
| DP-07 | Trusted device management (rename, revoke, block, re-pair) | P0 |
| DP-08 | Visibility modes: Everyone nearby, Trusted devices, Invisible | P0 |
| DP-09 | Pairing expiry, attempt limits, replay rejection, diagnostics | P0 |
| DP-10 | Ephemeral QR pairing invitation | P1 |
| DP-11 | In-app hotspot creation/join with consent & restore | P1 |
| DP-12 | Remote connection ID, rendezvous, ICE/STUN/TURN relay | P2 |
| DP-13 | Multi-device group transfers | P3 |

## Dynamic Work Stealing & Scheduling (`WS`)
| ID | Requirement | Priority |
|---|---|---|
| WS-01 | Shared logical queue of unfinished chunks; no permanent path ownership | P0 |
| WS-02 | Authenticated workers pull work when bounded in-flight window has capacity | P0 |
| WS-03 | Estimate per-path goodput, RTT, queue delay, failure rate | P0 |
| WS-04 | Reclaim expired/disconnected leases and safely retry on another path | P0 |
| WS-05 | Deduplicate verified chunks; commit each logical chunk exactly once | P0 |
| WS-06 | Tail straggler detection comparing wait ETA vs. restart ETA | P1 |
| WS-07 | Bounded speculative duplicate attempts (hedging) with cancel | P1 |
| WS-08 | Respect receiver backpressure, consent, memory budget, fairness | P0 |
