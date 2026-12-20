# ADR-007: Flush-Before-Commit & Safe Relative Destination Writes

- **Status:** Accepted (2026-12-20)
- **Context:** Crashes or hostile manifests can corrupt resumed files or escape the approved destination directory.
- **Decision:** Write verified chunks to app-owned `.nexfuse.part` staging files, `sync_data()` before committing durable `rusqlite` receipts, verify whole-file BLAKE3 before atomic rename, and enforce strict relative-path + reparse-point rejection.
- **Consequences:** Safe idempotent recovery and strong defense against traversal/symlink escapes.
