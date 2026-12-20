# NexFuse

**Connect more. Transfer faster.**

Offline-first, Rust-powered file transfer and migration engine with application-level multipath chunk aggregation (Ethernet, Wi-Fi, hotspot, and USB tethering).

- **Specification:** [NexFuse.md](NexFuse.md)
- **Documentation & SDLC:** [docs/progress.md](docs/progress.md)
- **Architecture:** Modular Monolith + Hexagonal Architecture (7-crate Cargo workspace)
- **Default dev port:** `45870` (configurable)
- **Default chunk size:** `4 MiB` (`64 KiB` small-file threshold, `1 MiB` max batch, `4` in-flight/path, `64 MiB` buffer budget)
- **Database:** SQLite (`rusqlite`, bundled)
- **Mandatory LAN budget:** ₹0 (zero internet dependency)

## Workspace Crates
- `crates/nexfuse-core` — shared config, types, errors, protocol, hexagonal ports, BLAKE3 helpers
- `crates/nexfuse-platform` — OS-specific adapters (`windows`, `linux`, `macos`, `android`, `ios`)
- `crates/nexfuse-network` — adapter enumeration, Wi-Fi connection manager, interface binding, path health
- `crates/nexfuse-storage` — volumes, destination preflight, safe path policy, `rusqlite` journal, staging
- `crates/nexfuse-turbo` — chunker, batcher, FIFO/DRR scheduler, tail-aware work stealing, failover
- `crates/nexfuse-transfer` — discovery, pairing, TLS (`rustls`) transport, sender & receiver
- `crates/nexfuse-cli` — headless CLI (`send`, `receive`, `env`)

## Quick Start (after installing Rust & MSVC Build Tools)
```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run -p nexfuse-cli -- --help
```

## Current Status
- Specification refined (`NexFuse.md` v1.1).
- Complete SDLC documentation created under `docs/`.
- Phase 0 workspace scaffolded; waiting on local `rustup` + Microsoft C++ Build Tools installation to compile and proceed with Phase 1 verification.
