# NexFuse — Device Discovery & Secure Pairing

**Module:** `nexfuse-transfer/src/discovery/` & `nexfuse-transfer/src/pairing/`  
**Requirements:** `DP-01`–`DP-13` (`DP-01`–`DP-09` P0)

## 1. Security Model
- Every device holds a persistent cryptographic identity keypair (private key in OS-protected storage; never plaintext SQLite).
- Friendly names, UUIDs, and mDNS broadcasts are **untrusted metadata**.
- **One peer identity, many paths:** Merge Ethernet, Wi-Fi, hotspot, and USB-tether endpoints under one device **only** after cryptographic proof of the same identity.
- **Trust ≠ Auto-Accept:** Even paired devices require explicit receiver approval for every transfer manifest and destination.

## 2. Pairing & Multi-Path Join Sequence

```mermaid
sequenceDiagram
  participant S as Sender
  participant R as Receiver
  S->>R: mDNS / UDP discovery or manual IP:45870
  S->>R: TLS handshake + key exchange
  R-->>S: Key exchange response
  Note over S,R: Both display & confirm transcript-bound SAS code
  S->>R: Confirm pairing & pin peer fingerprint
  R-->>S: Approved candidate endpoints
  S->>R: Interface-bound PATH_JOIN challenge (nonce)
  R-->>S: Authenticated path response
```

## 3. Visibility Modes (`DP-08`)
- **Everyone nearby:** Responds on approved private LAN interfaces.
- **Trusted devices:** Responds only to already-paired identities.
- **Invisible:** Stops unsolicited discovery responses; outbound and manual pairing remain available.

## 4. Defenses (`DP-09`)
- Ephemeral pairing sessions with timeout, attempt rate limits, replay nonce rejection, and bounded metadata parsing.
- Clear diagnostics when multicast is blocked, firewall drops port `45870`, or hotspot client isolation is active.
