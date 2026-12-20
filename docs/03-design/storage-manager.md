# NexFuse — Smart Storage & Destination Manager

**Crate:** `nexfuse-storage`  
**Requirements:** `ST-01`–`ST-12` (`ST-01`–`ST-08` P0)

## 1. Preflight & Safe Staging Flow

```mermaid
flowchart TD
  A["Incoming Offer / Manifest"] --> B["Receiver selects destination root"]
  B --> C["Validate relative paths & collisions"]
  C --> D["Check write permission & FS limits"]
  D --> E["Checked-arithmetic free space check + headroom"]
  E --> F{"Eligible & Approved?"}
  F -->|"No"| B
  F -->|"Yes"| G["Create .nexfuse.part staging file"]
  G --> H["Verified chunk writes at checked offset"]
  H --> I["Final BLAKE3 verify & atomic publish"]
```

## 2. Core Policies
- **Volume discovery (`ST-01`):** Enumerate drives with capacity, caller-available free bytes (`GetDiskFreeSpaceExW` on Windows / `fs2` / `sysinfo`), filesystem type, and read-only/removable flags.
- **Capacity check (`ST-03`):** Use `u64` checked arithmetic. Include missing chunks, staging overhead, and configurable safety margin. Never double-count verified staged bytes.
- **Path safety (`ST-04`):** Reject absolute paths, drive/UNC/device prefixes, `..` traversal, NUL bytes, Windows reserved names (`CON`, `PRN`, `AUX`, `NUL`, `COM1`–`9`, `LPT1`–`9`), trailing dots/spaces, alternate data streams (`:`), case collisions, and symlinks/junctions/reparse points.
- **Conflict policy (`ST-05`):** Skip verified identical, rename, or explicitly approved replace. Never silently overwrite or delete user files.
- **Staging & publish (`ST-08`):** Write into an app-owned temporary file inside the approved destination directory (`<name>.<transfer-id>.nexfuse.part`). Only after whole-file BLAKE3 verification matches, flush and atomically rename to the final filename.
- **Mid-transfer failure (`ST-06`):** Pause immediately on disk-full, permission loss, or removable drive disconnect; keep durable verified receipts only.
