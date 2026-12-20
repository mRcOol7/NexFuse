# NexFuse — Security Testing Plan

## 1. Automated Checks (DevSecOps)
- `cargo fmt --all -- --check`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo test --workspace`
- `cargo audit` / `cargo deny` (when installed; document availability in Phase 0)
- Secret check: confirm no private keys, passwords, or tokens are committed or logged.

## 2. Adversarial Scenarios
| Area | Test | Expected Outcome |
|---|---|---|
| Path traversal | `../evil.bin`, `C:\Windows\foo`, `\\server\share\x`, `CON.txt`, `file.txt:ads`, `dir. ` | Rejected before any filesystem call |
| Reparse points | Symlink/junction pointing outside destination | Rejected / skipped and reported |
| Frame bounds | Control frame length > `1 MiB`, chunk length > `4 MiB`, `u64` offset overflow | Connection aborted with typed error |
| TLS auth | Wrong fingerprint / untrusted cert / expired cert | Handshake rejected; 0 payload written |
| Approval gate | Receiver declines offer | Zero payload bytes sent; no temp file left behind |
| Data corruption | Bit flip in chunk body or wrong expected BLAKE3 | Rejected; staging file deleted/quarantined; never published |
| Credential hygiene | Inspect tracing logs after failed auth & Wi-Fi error | Zero secrets/passwords present |
