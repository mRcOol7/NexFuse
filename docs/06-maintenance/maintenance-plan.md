# NexFuse — Maintenance Plan

## 1. Issue Triage & Backlog Flow
- Track bugs, security reports, and feature requests in GitHub Issues (free tier).
- Classify severity: `Critical` (data loss / security / crash), `High` (broken multipath / resume), `Medium` (UX / perf regression), `Low` (enhancement).
- Every verified bug fix includes a regression test tied to a requirement/test ID.

## 2. Dependency & Security Maintenance
- Periodically update Rust dependencies and run `cargo test` + `cargo audit` / `cargo deny`.
- Monitor `rustls`, `tokio`, `rusqlite`, `blake3`, and `tauri` security advisories.
- Keep CI pinned to free quotas; local builds must always remain self-sufficient.

## 3. Zero-Cost Sustainability
- Core LAN transfer, multipath aggregation, encryption, resume, and diagnostics remain permanently free and offline-capable.
- Any future remote relay or optional paid tier requires separate owner approval and explicit cost/quota controls.
