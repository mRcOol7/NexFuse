# NexFuse — Software Requirements Specification (SRS)

**Version:** 1.0  
**Date:** 2026-12-20  
**Master Reference:** [NexFuse.md](../../NexFuse.md)

## 1. Purpose & Scope
This SRS indexes the authoritative functional and non-functional requirements for **NexFuse** (Windows 11 x86-64 LAN MVP first; cross-platform extensible protocol).

Detailed catalogs:
- [functional-requirements.md](functional-requirements.md) — `FR`, `NM`, `ST`, `DP`, `WS`
- [non-functional-requirements.md](non-functional-requirements.md) — `NFR-01`–`NFR-08`
- [use-cases.md](use-cases.md) — primary and alternate user flows

## 2. Actors
- **Sender:** Selects files/folders, discovers or enters receiver endpoint, confirms pairing, initiates transfer.
- **Receiver:** Confirms pairing, approves manifest, selects destination folder, approves storage/overwrite policy, accepts or rejects incoming transfer.
- **Local Device Owner:** Authorizes optional metered/cellular paths, firewall rules, and app-managed Wi-Fi changes.
- **Optional Administrator:** Configures narrowly scoped private-network firewall rules if required by policy (never disables firewall).

## 3. Operating Environment
- **MVP:** Windows 11 x86-64 (Windows 10 22H2 legacy target).
- **Zero-Cost LAN:** No account, cloud service, or internet connection required.
- **Default Port:** TCP `45870` (configurable).

## 4. Confirmed Quantitative Constraints
| Parameter | Value |
|---|---|
| Default logical chunk size | `4 MiB` |
| Small-file batching threshold | `64 KiB` |
| Maximum batch payload | `1 MiB` |
| Initial in-flight chunks per path | `4` |
| Global payload buffer budget | `64 MiB` per process |
| Default network selection mode | Smart Auto |
| Mandatory infrastructure budget | ₹0 |

## 5. Priority Definitions
- **P0:** Mandatory for Windows LAN MVP release gates.
- **P1:** High-value enhancement after core multipath correctness passes (e.g., hedging, QR pairing, timestamp preservation, drive recommendations).
- **P2:** Later desktop/migration/platform expansion (e.g., migration profiles, multi-drive placement, remote relay).
- **P3:** Long-term optional capabilities (e.g., iOS, ChromeOS, browser companion, group transfers).
