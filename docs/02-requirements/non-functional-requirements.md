# NexFuse — Non-Functional Requirements

| ID | Category | Requirement | Target / Verification Metric | Priority |
|---|---|---|---|---|
| NFR-01 | Integrity | Final file/chunk equality verified via BLAKE3 before publishing | 0 corrupt bytes published; exact hash match | P0 |
| NFR-02 | Memory | Bounded resource usage independent of file size | Global payload buffer ≤ `64 MiB` configurable; constant RSS growth on 100 GB file | P0 |
| NFR-03 | Performance | Controlled comparison of multipath vs. fastest single path | Median of ≥3 runs; experimental target ≥20% gain on independent paths | P0 |
| NFR-04 | Privacy & Cost | Offline-first LAN operation; zero mandatory telemetry or paid infra | ₹0 recurring cost; works with WAN disconnected | P0 |
| NFR-05 | Portability | Shared core protocol and hexagonal OS adapters | Clean compile boundary; explicit runtime capability flags | P1 |
| NFR-06 | Accessibility | Keyboard nav, visible focus, contrast, screen-reader labels | WCAG AA basics verified on Tauri UI (Phase 6) | P1 |
| NFR-07 | Security | Mutual auth, strict path policy, secret-free logs, bounded decoders | Reject traversal, reparse escapes, replay, oversized frames | P0 |
| NFR-08 | Reliability | Safe recovery from crash, disk full, path loss, locked/changed source | No lost durable ACKed progress; explicit error/partial states | P0 |
