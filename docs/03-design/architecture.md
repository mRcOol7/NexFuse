# NexFuse — Consolidated Workspace Architecture

**Pattern:** Modular Monolith + Hexagonal Architecture (ports & adapters)

## 1. Crate Dependency Graph

```mermaid
flowchart TD
  CLI["nexfuse-cli"] --> TRANSFER["nexfuse-transfer"]
  CLI --> TURBO["nexfuse-turbo"]
  CLI --> STORAGE["nexfuse-storage"]
  CLI --> NETWORK["nexfuse-network"]
  CLI --> CORE["nexfuse-core"]
  TRANSFER --> CORE
  TRANSFER --> STORAGE
  TRANSFER --> NETWORK
  TRANSFER --> TURBO
  TURBO --> CORE
  STORAGE --> CORE
  NETWORK --> CORE
  NETWORK --> PLATFORM["nexfuse-platform"]
  PLATFORM --> CORE
```

## 2. Crate Responsibilities (Single Source of Truth)
| Crate | Responsibilities | Notes |
|---|---|---|
| `nexfuse-core` | Shared config (`45870`, `4 MiB`, `64 KiB`, `1 MiB`, `4`, `64 MiB`), domain types, typed errors, wire message definitions, hexagonal trait ports, BLAKE3 helpers | Zero OS-specific code |
| `nexfuse-platform` | OS adapters (`windows`, `linux`, `macos`, `android`, `ios` modules via `cfg`), capability detection | Safe `cfg` isolation |
| `nexfuse-network` | Adapter enumeration, native Wi-Fi connection manager, route probing, interface binding (`IP_UNICAST_IF`), path health & metering | Consolidates earlier `nexfuse-network-manager` |
| `nexfuse-storage` | Volume enumeration, destination preflight, path traversal defenses, staging offset writes, `rusqlite` journal & manifest index, atomic publish | Uses `rusqlite` (bundled) |
| `nexfuse-turbo` | 4 MiB chunker, 64 KiB/1 MiB small-file batcher, FIFO baseline → byte-based DRR scheduler, dynamic work stealing, tail awareness, failover | Platform-independent |
| `nexfuse-transfer` | `discovery/` (mDNS + UDP fallback), `pairing/` (SAS + trust), TLS transport (`rustls`), session control, single- & multi-path sender/receiver | Consolidates earlier `nexfuse-discovery` & `nexfuse-pairing` |
| `nexfuse-cli` | Headless `send`, `receive`, `env`, and benchmark commands | Shared core for Phase 6 Tauri app |

## 3. Architectural Principles
- **Cross-platform by construction:** Core logic never imports Windows APIs directly.
- **No premature microservices:** Single workspace, single binary; split crates only when justified.
- **CLI first:** `apps/desktop` (Tauri 2 + React + TS) is deferred until the Phase 3 multipath PoC passes.
