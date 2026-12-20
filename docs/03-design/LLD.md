# NexFuse — Low-Level Design (LLD)

## 1. Key Hexagonal Ports (`nexfuse-core`)
- `PlatformAdapter`: `enumerate_adapters()`, `capabilities()`, `platform_name()`.
- `NetworkManager`: `scan_wifi()`, `connect()`, `disconnect()`, `bind_socket()`.
- `StoragePort`: `list_volumes()`, `preflight_destination()`, `create_staging()`, `write_chunk_at()`, `flush_and_publish()`.
- `TransferStore`: `save_transfer()`, `upsert_manifest_page()`, `commit_receipt()`, `load_missing_chunks()`.
- `ChunkScheduler`: `lease_next()`, `ack_verified()`, `expire_stale_leases()`, `metrics_snapshot()`.

## 2. Transfer Sequence (Multipath Target)

```mermaid
sequenceDiagram
  participant S as Sender
  participant R as Receiver
  S->>R: HELLO + TLS Authenticate
  S->>R: MANIFEST (paged, 4 MiB chunk layout)
  R-->>S: ACCEPT (destination preflight OK, session token)
  par Path A (Ethernet)
    S->>R: PATH_JOIN + CHUNK A
    R-->>S: Durable ACK A
  and Path B (Wi-Fi)
    S->>R: PATH_JOIN + CHUNK B
    R-->>S: Durable ACK B
  end
  S->>R: COMPLETE request
  R->>R: Final BLAKE3 check + atomic publish
  R-->>S: COMPLETE receipt
```

## 3. Transfer State Machine

```mermaid
stateDiagram-v2
  [*] --> Scanning
  Scanning --> ManifestReady
  ManifestReady --> AwaitingApproval
  AwaitingApproval --> Rejected
  AwaitingApproval --> Transferring
  Transferring --> Paused
  Paused --> Transferring
  Transferring --> Recovering
  Recovering --> Transferring
  Recovering --> Paused
  Transferring --> Verifying
  Verifying --> Completed
  Verifying --> Failed
  Transferring --> Cancelled
  Paused --> Cancelled
  Completed --> [*]
  Rejected --> [*]
  Failed --> [*]
  Cancelled --> [*]
```

## 4. Concurrency & Resource Discipline
- Bounded Tokio channels (`mpsc`) and semaphore-enforced `64 MiB` global payload budget.
- Initial `4` in-flight chunks per path, adjusted dynamically by receiver credits.
- Never hold async locks across disk or network I/O.
- Blocking filesystem and BLAKE3 work runs inside `tokio::task::spawn_blocking` with bounded concurrency.
- Use unique `lease_generation` values on chunk attempts so late/duplicate ACKs are handled idempotently.
