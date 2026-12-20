# NexFuse — Use Cases

## UC-01: Local Single-File or Folder Transfer (Smart Auto)
- **Actors:** Sender, Receiver
- **Preconditions:** Both devices run NexFuse on a reachable local network (no internet required).
- **Main Flow:**
  1. Sender selects files/folders; scanner builds paged manifest in SQLite (or streams single-file metadata in Phase 1).
  2. Sender discovers Receiver (or uses manual IP:`45870`) and completes authenticated pairing (SAS code match on both devices).
  3. Endpoints exchange approved candidate interfaces and validate reachability with authenticated probes.
  4. Sender sends manifest offer; Receiver runs storage/path preflight (`ST-01`–`ST-04`), chooses destination folder, resolves conflicts, and clicks/enters explicit **Accept**.
  5. Scheduler dispatches 4 MiB chunks (and ≤1 MiB batches of ≤64 KiB files) across verified bound paths.
  6. Receiver verifies BLAKE3 digest per chunk, writes to staging file by checked offset, flushes, records durable receipt, and sends durable ACK.
  7. After final chunk and whole-file BLAKE3 verification, Receiver atomically publishes files and sends completion receipt.
- **Alternate / Exception Flows:**
  - *Receiver rejects offer:* Transfer moves to `Rejected`; no payload bytes transmitted.
  - *Insufficient disk space / read-only destination:* Preflight blocks acceptance with exact required vs. available bytes.
  - *Path drops mid-transfer:* Unacknowledged leases expire and reassign to healthy paths; if all paths drop, state transitions to `Paused` durably.
  - *Disk full mid-transfer:* Scheduler pauses, commits durable receipts only, reports additional bytes needed.
  - *Hash mismatch / corrupt chunk:* Chunk rejected, error logged, retried up to retry budget or marked `Failed`.
  - *App crash / PC reboot:* On restart, both endpoints reauthenticate, reconcile `rusqlite` receipts + staging file, and resume missing chunks only.

## UC-02: In-App Wi-Fi Connection & Dual-Path Setup
- **Actors:** Device Owner
- **Main Flow:** User opens Networks view → NexFuse enumerates internal Wi-Fi, USB Wi-Fi, Ethernet, USB tether → scans SSIDs per adapter → user connects USB Wi-Fi to secondary hotspot → NexFuse verifies IP readiness & peer reachability → marks path eligible without disconnecting primary adapter.
- **Alternate:** Permission denied / single-radio limit / metered path → explains constraint honestly, excludes metered path unless explicitly enabled with byte cap.

## UC-03: Developer / Game Folder Migration (P2)
- **Actors:** Sender, Receiver
- **Main Flow:** User selects React Native/Android/Flutter project or game folder → previews exclusions (`node_modules`, `build`, `.gradle`) → explicitly approves or excludes signing keys/secrets → executes UC-01.
