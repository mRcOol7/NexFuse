# NexFuse — Database Design (`rusqlite`)

**Engine:** SQLite via `rusqlite` (bundled, WAL mode enabled, `synchronous = FULL` for durable commits).  
**Note:** Private cryptographic keys are **never** stored in plaintext SQLite; store them in OS-protected storage (e.g., Windows Credential Manager / DPAPI).

## 1. Entity-Relationship Diagram

```mermaid
erDiagram
  DEVICE ||--o{ TRANSFER : participates
  TRANSFER ||--|{ ROOT : maps
  ROOT ||--|{ FILE_ENTRY : contains
  FILE_ENTRY ||--o{ CHUNK_RECEIPT : tracks
  TRANSFER ||--o{ PATH_SAMPLE : measures
  TRANSFER ||--o{ TRANSFER_ERROR : logs
  DEVICE {
    string device_id PK
    string public_key_fp
    string display_name
    string trust_state
  }
  TRANSFER {
    string transfer_id PK
    string peer_id FK
    string direction
    string state
    string manifest_hash
    string destination_root
  }
  ROOT {
    int root_id PK
    string transfer_id FK
    string display_name
    string dest_subpath
  }
  FILE_ENTRY {
    int entry_id PK
    string transfer_id FK
    int root_id FK
    string relative_path
    string entry_type
    int size_bytes
    int chunk_size
    int chunk_count
    string expected_hash
  }
  CHUNK_RECEIPT {
    int entry_id PK
    int chunk_index PK
    string chunk_hash
    string durability_state
    int lease_generation
  }
  PATH_SAMPLE {
    int sample_id PK
    string transfer_id FK
    string path_id
    int bytes_verified
    int elapsed_ms
  }
  TRANSFER_ERROR {
    int error_id PK
    string transfer_id FK
    string code
    string message_redacted
  }
```

## 2. Integrity & Durability Rules
- Composite primary key `(entry_id, chunk_index)` on `CHUNK_RECEIPT`.
- All byte counts and offsets use `i64` with checked conversions (`u64` in Rust).
- **Flush-before-commit rule:** Data is written to the staging file and flushed (`sync_data()`) **before** inserting/updating `CHUNK_RECEIPT` with `durability_state = 'durable'`.
- On restart, reconcile `CHUNK_RECEIPT` against staging file size and rehash uncertain chunks.
- Schema versioned via `PRAGMA user_version` with forward-only migrations.
