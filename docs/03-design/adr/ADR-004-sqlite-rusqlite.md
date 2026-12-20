# ADR-004: SQLite via `rusqlite`

- **Status:** Accepted (2026-12-20)
- **Context:** §6/§17 listed `sqlx` while §41/§44/§53 listed `rusqlite`.
- **Decision:** Use `rusqlite` with `bundled` feature for local manifest index, durable chunk receipts, and transfer metadata. Run DB operations on dedicated blocking tasks.
- **Consequences:** Eliminates async SQL pool complexity and external DB dependencies; keeps builds self-contained and ₹0.
