# NexFuse — Durable Recovery Engine

**Crates:** `nexfuse-storage` + `nexfuse-transfer`  
**Requirements:** `FR-06`, `ST-06`–`ST-08`, `NFR-08`

## 1. Flush-Before-Commit Protocol
```mermaid
flowchart LR
  V["Verify chunk BLAKE3"] --> W["Write to .nexfuse.part at offset"]
  W --> F["sync_data() flush to disk"]
  F --> C["Commit CHUNK_RECEIPT in rusqlite"]
  C --> A["Send Durable ACK to sender"]
```

A crash **before** SQLite commit triggers safe idempotent retransmission; it **never** reports false durable progress.

## 2. Restart Reconciliation
1. Reauthenticate peer and verify matching `transfer_id` + `manifest_hash`.
2. Revalidate destination volume identity, permissions, and staging file presence.
3. Cross-check `CHUNK_RECEIPT` records against staging file length; rehash any uncertain boundary chunks.
4. Resume only missing/unverified chunks.
5. Invalidate affected files if the sender detects source modification.

## 3. Failure Outcomes
- **Single path loss:** Requeue unacknowledged leases onto remaining healthy paths.
- **All paths lost:** Transition to `Paused` durably; resume when a verified path returns.
- **Disk full / drive removed:** Stop new dispatches, preserve durable state, report required additional bytes.
- **Final verification:** Whole-file BLAKE3 must match before atomic publish; corrupt files are never published.
- **Cancellation:** Offer keep-partial (for later resume) or delete **only** app-owned `.nexfuse.part` files.
