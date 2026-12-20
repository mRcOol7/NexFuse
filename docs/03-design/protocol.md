# NexFuse — Wire Protocol Design

**Version:** `1` (draft v1 for Phase 1–2 implementation)  
**Transport:** TCP + TLS (`rustls`), default port `45870` (configurable).

## 1. Framing
Each control message is length-prefixed:
- `4 bytes` big-endian payload length (bounded; max control frame `1 MiB` initially)
- `N bytes` UTF-8 JSON envelope (Phase 1–2 baseline; binary framing evaluated via benchmarks later)

Data chunks use a length-prefixed header followed by raw streaming payload bytes (never base64-encoded):
- `4 bytes` header length + JSON `ChunkHeader` (`transfer_id`, `entry_id`, `chunk_index`, `offset`, `length`, `blake3_hex`, `lease_generation`)
- `length` raw bytes (`<= 4 MiB` for standard chunk; `<= 1 MiB` for small-file batch)

## 2. Message Types
| Message | Plane | Direction | Purpose |
|---|---|---|---|
| `HELLO` | Control | Both | Protocol version, device ID, role, capabilities |
| `PAIR` | Control | Both | Authenticated key exchange & SAS confirmation (Phase 2+) |
| `OFFER` / `MANIFEST` | Control | Sender → Receiver | File/folder metadata (single-file in Phase 1; paged `1,000` entries in Phase 5) |
| `ACCEPT` / `REJECT` | Control | Receiver → Sender | Explicit approval, session token, destination readiness / rejection reason |
| `PATH_JOIN` | Data | Sender → Receiver | Bind an additional authenticated socket to existing session token |
| `CHUNK` | Data | Sender → Receiver | Chunk header + raw bytes (`4 MiB` default) |
| `BATCH` | Data | Sender → Receiver | Packed small files (`≤64 KiB` each, `≤1 MiB` total payload) |
| `ACK` | Control/Data | Receiver → Sender | Durable verified acknowledgment (`entry_id`, `chunk_index`, `lease_generation`) |
| `PAUSE` / `RESUME` / `CANCEL` | Control | Both | Lifecycle control |
| `COMPLETE` | Control | Both | Final whole-file BLAKE3 verification and atomic publish receipt |
| `ERROR` | Control | Both | Typed error code and redacted human-readable message |

## 3. Limits & Validation
- Reject unknown protocol major versions.
- Reject `chunk_length > negotiated_chunk_size` or `offset + length > file_size` (checked arithmetic).
- Reject duplicate conflicting chunks; idempotently ACK already-durable identical chunks.
- Require TLS 1.3 (or TLS 1.2+) via `rustls`; never bypass certificate verification on physical networks.
- In Phase 1, `--tls-cert` / `--tls-key` or ephemeral self-signed certs with printed SHA-256 fingerprint verification support authenticated LAN transfers without external CAs.
