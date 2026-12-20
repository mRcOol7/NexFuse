# NexFuse

**Connect more. Transfer faster.**

Offline-first, Rust-powered file transfer and migration engine with application-level multipath chunk aggregation (Ethernet, Wi-Fi, hotspot, and USB tethering).

- **Specification:** [NexFuse.md](NexFuse.md)
- **Progress & evidence:** [docs/progress.md](docs/progress.md)
- **Architecture:** Modular Monolith + Hexagonal Architecture (7-crate Cargo workspace)
- **Default dev port:** `45870` (configurable)
- **Default chunk size:** `4 MiB` (`64 KiB` small-file threshold, `1 MiB` max batch, `4` in-flight/path, `64 MiB` buffer budget)
- **Database:** SQLite (`rusqlite`, bundled)
- **Mandatory LAN budget:** ₹0 (zero internet dependency)

## Workspace Crates
- `crates/nexfuse-core` — shared config, protocol v1 (`HELLO`, `OFFER`, `ACCEPT`, `PATH_JOIN`, `HEARTBEAT`, `GOODBYE`, `ACK`, `COMPLETE`), `ReplayGuard`, `PathHealth`, BLAKE3 helpers
- `crates/nexfuse-platform` — official Windows `GetAdaptersAddresses`, `IP_UNICAST_IF` / `IPV6_UNICAST_IF` binding, runtime capabilities
- `crates/nexfuse-network` — adapter diffing, reachability probes, per-interface metrics
- `crates/nexfuse-storage` — safe relative-path validation, `fs2` capacity preflight, streaming BLAKE3, `.nexfuse.part` staging with `preserve_for_resume()`
- `crates/nexfuse-turbo` — shared pull `ChunkScheduler` (`Fifo`, `NaivePull`, `ThroughputAware`, `TailAware`), leases, backpressure, deterministic virtual-clock simulator (Scenarios A–G)
- `crates/nexfuse-transfer` — pinned SHA-256 `rustls` TLS (`aws-lc-rs`), single-path & multipath `PATH_JOIN` engines
- `crates/nexfuse-cli` — headless `nexfuse` CLI

## Build & Verify
```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test -p nexfuse-transfer --features test-hooks
cargo build --release -p nexfuse-cli
```

## CLI Commands & Examples
```powershell
# Compiled defaults and OS capabilities
.\target\release\nexfuse.exe info
.\target\release\nexfuse.exe capabilities

# Enumerate local network adapters via official Windows APIs (read-only)
.\target\release\nexfuse.exe adapters

# Run deterministic virtual-clock scheduler simulations (Scenarios A & B)
.\target\release\nexfuse.exe simulate

# Single-path authenticated TLS receive / send (port 45870 default)
.\target\release\nexfuse.exe receive --dest D:\Received --bind 127.0.0.1 --port 45870
.\target\release\nexfuse.exe send --file .\sample.bin --to 127.0.0.1 --port 45870 --fingerprint <SHA256_FROM_RECEIVER>

# Multipath PATH_JOIN TLS receive / send (localhost sockets are simulated, not physical bonding)
.\target\release\nexfuse.exe multipath-receive --dest D:\Received --bind 127.0.0.1 --port 45870
.\target\release\nexfuse.exe multipath-send --file .\sample.bin --to 127.0.0.1 --port 45870 --fingerprint <SHA256> --path-map WIFI_SRC_IP%WIFI_IDX=WIFI_DST_IP:45870 --path-map ETH_SRC_IP%ETH_IDX=ETH_DST_IP:45870

# Recursive folder transfer (empty dirs, zero-byte, Unicode/Gujarati/Hindi, small-file batching + 4 MiB chunks)
.\target\release\nexfuse.exe folder-receive --dest D:\Received --bind 127.0.0.1 --port 45870 --journal .\rx.db
.\target\release\nexfuse.exe folder-send --dir .\my-folder --to 127.0.0.1 --port 45870 --fingerprint <SHA256> --journal .\tx.db

# Recursive folder scan & SQLite transfer lifecycle CLI
.\target\release\nexfuse.exe scan --dir .\my-folder --journal .\nexfuse_journal.db --transfer-id tx-1
.\target\release\nexfuse.exe transfers --journal .\nexfuse_journal.db list
.\target\release\nexfuse.exe transfers --journal .\nexfuse_journal.db show --id tx-1
.\target\release\nexfuse.exe transfers --journal .\nexfuse_journal.db pause --id tx-1
.\target\release\nexfuse.exe transfers --journal .\nexfuse_journal.db cancel --id tx-1
.\target\release\nexfuse.exe transfers --journal .\nexfuse_journal.db history
```

## Current Status
- **Phase 0 & Phase 1:** Verified (1 GiB loopback independent-process test: `9.707 s` transfer, `12.58 MiB` sender / `13.57 MiB` receiver peak RAM, exact BLAKE3 match).
- **Phase 2 & Phase 3 (software):** Multipath session protocol, `PATH_JOIN`, replay guard, tail-aware chunk scheduler, virtual-clock simulator (A–G), Windows adapter enumeration + `IP_UNICAST_IF` binding, and simulated localhost multipath tests complete.
- **Physical two-device Wi-Fi + Ethernet validation:** **Pending** (Ethernet currently disconnected; second laptop unavailable).
- **Tauri 2 desktop UI:** Deferred until physical multipath PoC passes.
