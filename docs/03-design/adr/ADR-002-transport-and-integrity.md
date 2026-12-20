# ADR-002: TCP + `rustls` + BLAKE3 on Port `45870`

- **Status:** Accepted (2026-12-20)
- **Context:** Multipath needs independent socket binding per OS interface, strong encryption without external CAs, and fast integrity verification.
- **Decision:** Use TCP + `rustls` (TLS) with BLAKE3 hashing and configurable default port `45870`. Evaluate QUIC (`quinn`) only as a later optional transport.
- **Consequences:** Straightforward Windows socket binding (`IP_UNICAST_IF`), high throughput hashing, no custom cryptography.
