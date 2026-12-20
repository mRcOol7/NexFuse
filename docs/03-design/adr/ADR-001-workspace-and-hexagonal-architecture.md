# ADR-001: Modular Monolith & 7-Crate Workspace

- **Status:** Accepted (2026-12-20)
- **Context:** Earlier sections proposed conflicting crate layouts (`nexfuse-network-manager`, `nexfuse-discovery`, `nexfuse-pairing`).
- **Decision:** Consolidate into 7 crates: `nexfuse-core`, `nexfuse-platform`, `nexfuse-network`, `nexfuse-storage`, `nexfuse-turbo`, `nexfuse-transfer`, `nexfuse-cli`. Use Hexagonal Architecture (trait ports in `nexfuse-core`, OS adapters in `nexfuse-platform`).
- **Consequences:** Faster compilation, clear boundaries, zero microservice overhead, clean path to cross-platform builds and Phase 6 Tauri integration.
