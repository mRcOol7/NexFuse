# NexFuse — Release Checklist

Pre-release gate for every tagged milestone (`v0.x.y` prerelease before `v1.0.0`):

- [ ] All P0 requirements for the target phase pass verification with recorded evidence.
- [ ] `cargo fmt --all -- --check` passes.
- [ ] `cargo clippy --workspace --all-targets -- -D warnings` passes.
- [ ] `cargo test --workspace` passes.
- [ ] Zero hardcoded secrets, private keys, or paid API dependencies.
- [ ] Dependency licenses audited (FOSS compatible, ₹0 mandatory spend).
- [ ] `NexFuse.md`, `docs/progress.md`, and `CHANGELOG`/commit history updated.
- [ ] SHA-256 checksums generated for release binaries.
- [ ] Clean-machine install, launch, transfer, and hash verification tested (for Phase 7+).
- [ ] Signing status documented honestly (unsigned/self-signed dev build vs. SignPath/Store/OV).
- [ ] Rollback plan verified ([rollback.md](rollback.md)).
