# NexFuse — Recursive Transfer & Streaming Manifest Engine

**Crates:** `nexfuse-storage` (scanner/manifest index) + `nexfuse-turbo` (chunker/batcher)  
**Requirements:** `FR-03`, `FS-G1`–`FS-G12`

## 1. Design Goals
- Support deeply nested directories, empty folders, zero-byte files, duplicate basenames in different directories, and 100 GB+ files **without** ZIP staging or loading manifests into RAM.
- Preserve relative directory structure mapped onto the receiver-selected root (`root_id`).

## 2. Streaming Pipeline

```mermaid
flowchart LR
  S["walkdir Recursive Scanner"] --> DB[("rusqlite Manifest Index")]
  DB --> MP["Paged Manifest (1,000 entries/page)"]
  MP --> Q["Approved File Queues"]
  Q --> C["4 MiB Chunker / 64 KiB Batcher"]
  C --> T["Authenticated Path Workers"]
```

## 3. Chunking & Small-File Batching Defaults
| Setting | Confirmed Default |
|---|---|
| Logical chunk size | `4 MiB` (shorter final chunk; 0 chunks for empty files) |
| Small-file threshold | `64 KiB` |
| Max batch payload | `1 MiB` (each record individually hashed & ACKed) |
| Manifest page size | `1,000` entries + bounded byte cap |
| Global payload buffer budget | `64 MiB` |

## 4. Edge-Case Handling
- **Symlinks / junctions / reparse points:** Skipped and reported by default to prevent loops and escapes.
- **Locked / changing sources:** Detect size/mtime/hash drift; report retry/skip/partial outcome rather than silently pretending success.
- **Optional Zstd compression (later):** Disabled for already-compressed formats; strictly bounded decompression limits.
