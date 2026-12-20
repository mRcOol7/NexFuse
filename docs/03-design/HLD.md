# NexFuse — High-Level Design (HLD)

## 1. System Overview
NexFuse is a peer-to-peer offline LAN file transfer system built as a **Modular Monolith with Hexagonal Architecture**. Both sender and receiver run the same core binary (CLI first; Tauri 2 desktop wrapper in Phase 6).

```mermaid
flowchart LR
  subgraph Sender
    CLI_S["CLI / Tauri UI"] --> CORE_S["Transfer Orchestrator"]
    CORE_S --> SCHED["FIFO / DRR Scheduler"]
    CORE_S --> DB_S[("rusqlite State")]
    SCHED --> NET_S["Network Manager & Bound Sockets"]
  end
  subgraph Receiver
    NET_R["Authenticated TLS Listeners"] --> VAL["Chunk & Path Validator"]
    VAL --> STG["Staging Offset Writer"]
    STG --> PUB["Verify & Atomic Publish"]
    VAL --> DB_R[("rusqlite Receipts")]
  end
  NET_S -->|"Ethernet TLS"| NET_R
  NET_S -->|"Wi-Fi TLS"| NET_R
  NET_S -->|"Approved Tether TLS"| NET_R
```

## 2. Trust Boundaries
1. **UI / CLI → Native Core:** Typed commands validate adapter IDs, paths, and limits; secrets never enter UI state or logs.
2. **Untrusted LAN → Peer Discovery & TLS:** Advertisements are untrusted hints; every control and data connection requires authenticated TLS and session binding.
3. **Authenticated Peer → Local Filesystem:** Manifests and relative paths are untrusted; writes are confined to the receiver-approved destination root.
4. **Update Service → Binary (later):** Signed updater artifacts separated from OS executable signing.

## 3. Control Plane vs. Data Plane
- **Control plane:** Peer discovery, pairing, capability exchange, paged manifest offer, receiver approval, path probes, pause/resume/cancel, completion receipts.
- **Data plane:** Concurrent authenticated TLS streams transferring 4 MiB chunks and ≤1 MiB small-file batches with bounded credits and durable ACKs.

## 4. Deployment View (MVP)
- **Topology:** Windows 11 x86-64 Peer A ↔ Peer B over LAN (Ethernet, Wi-Fi, hotspot, or USB tether).
- **Port:** TCP `45870` (configurable).
- **No external services:** Zero cloud, relay, or database servers required.
