# ADR-003: Chunking, Small-File Batching & Buffer Budget

- **Status:** Accepted (2026-12-20)
- **Context:** §5 listed `8 MiB` chunks while §49 and §51 listed `4 MiB`.
- **Decision:** Standardize on `4 MiB` logical chunks, `64 KiB` small-file threshold, `1 MiB` max batch payload, `4` initial in-flight chunks/path, and `64 MiB` global payload buffer budget.
- **Consequences:** Better multipath granularity and lower tail delay on slower hotspots while keeping RAM strictly bounded. Chunk size stays configurable for future benchmarks.
