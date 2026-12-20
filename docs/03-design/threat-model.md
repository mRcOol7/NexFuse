# NexFuse — Threat Model (STRIDE Summary)

**Date:** 2026-12-20  
**Scope:** Windows 11 LAN MVP (control plane, data plane, local filesystem, credentials, UI IPC)

| Threat (STRIDE) | Attack Vector | Impact | Mitigation | Verification |
|---|---|---|---|---|
| **S**poofing | Fake mDNS advertisement or rogue peer claiming friendly name | Unauthorized sender / MITM | Transcript-bound SAS pairing, pinned TLS identity, session-bound `PATH_JOIN` | DP-G2, DP-G4, T-02 |
| **T**ampering | Bit flips or active LAN injection into chunk stream | Corrupt file published | `rustls` TLS + per-chunk and whole-file BLAKE3 verification before publish | T-03, WS-G6 |
| **T**ampering | Stale/duplicate chunk overwrites committed data | Silent corruption | Single commit arbiter, unique lease generation, reject conflicting duplicates | WS-G5 |
| **R**epudiation | Unclear approval or silent overwrite | Data loss dispute | Explicit receiver approval event, conflict policy choice, redacted transfer history | ST-G3, DP-G6 |
| **I**nformation Disclosure | Wi-Fi password or private key logged / stored in SQLite | Credential compromise | OS-managed Wi-Fi profiles, OS-protected key store, secret redaction in logs | NM-G6, DP-G8 |
| **I**nformation Disclosure | Unsolicited discovery leaks device info on public Wi-Fi | Metadata tracking | Visibility modes (`Everyone`, `Trusted`, `Invisible`); default private networks | DP-G8 |
| **D**enial of Service | Oversized manifest/frame, decompression bomb, discovery flood | OOM / disk exhaustion | Bounded frames (`1 MiB` control), `64 MiB` buffer budget, rate limits, space preflight | ST-G2, FS-G9, DP-G8 |
| **E**levation of Privilege | Path traversal (`..`), UNC/device paths, symlink/junction race | Arbitrary file write | Strict relative path validator, no-follow/reparse rejection, approved root confinement | ST-G6, FS-G9 |
| **E**levation of Privilege | Silent cellular data usage or firewall weakening | Financial / security exposure | Default deny metered paths; never disable Windows Firewall | T-07, NM-G6 |

## Security Invariants
- Never disable TLS certificate verification as a shortcut on physical networks.
- Never execute received files or auto-accept transfers from paired devices.
- Never store plaintext credentials in code, SQLite, logs, or frontend storage.
