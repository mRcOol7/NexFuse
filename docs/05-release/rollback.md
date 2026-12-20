# NexFuse — Rollback & Recovery Plan

## 1. Source Code Rollback
- Every phase ends with a clean Git checkpoint commit/tag.
- To roll back a regressed change without rewriting shared history, use `git revert <commit>`.
- Never roll back to a version with a known critical security or data-corruption vulnerability; patch forward instead.

## 2. User Data & Staging Safety
- Upgrades and rollbacks must **never** delete user files or silently wipe app-owned `.nexfuse.part` staging files.
- Database schema changes (`PRAGMA user_version`) are forward-only; if a downgrade cannot read a newer schema, fail cleanly with instructions rather than overwriting the database.

## 3. Release Artifact Rollback
- Retain prior verified checksummed binaries in GitHub Releases.
- Document known issues and affected versions in release notes before directing users to reinstall a prior safe build.
