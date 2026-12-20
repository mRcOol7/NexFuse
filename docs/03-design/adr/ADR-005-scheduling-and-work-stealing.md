# ADR-005: FIFO Baseline → Adaptive DRR & Tail-Aware Work Stealing

- **Status:** Accepted (2026-12-20)
- **Context:** Complex schedulers and speculative hedging add correctness risk if built before a clean baseline exists.
- **Decision:** Implement FIFO shared pull scheduling first as a measurable baseline (Phase 1–3), then evolve to byte-based Deficit Round Robin (DRR) + tail-aware dispatch (Phase 4). Gate speculative hedging behind P1 after durability/idempotency proofs pass.
- **Consequences:** Clean benchmark comparisons and lower bug surface area.
