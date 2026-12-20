# ADR-006: Bilateral Network Consent & Smart Auto Default

- **Status:** Accepted (2026-12-20)
- **Context:** Different sections used inconsistent mode names (Reliable/Data saver/Custom vs. Failover/Eco/Manual).
- **Decision:** Default to **Smart Auto** with standardized modes: `Smart Auto`, `Turbo`, `Failover / Reliable`, `Eco / Data saver`, `Manual / Custom`. Each endpoint governs its own adapters and must explicitly opt in to metered/cellular paths.
- **Consequences:** Consistent UX, zero silent mobile data charges, no unilateral remote network changes.
