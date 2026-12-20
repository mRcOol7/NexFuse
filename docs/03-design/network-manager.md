# NexFuse — Integrated Network Connection Manager

**Crate:** `nexfuse-network` (delegating OS primitives to `nexfuse-platform`)  
**Requirements:** `NM-01`–`NM-10` (P0 Windows-first)

## 1. Purpose
Allow users to inspect adapters, scan nearby Wi-Fi, connect/disconnect selected adapters, validate peer reachability, and bind sockets to independent interfaces—without routinely opening system network settings and without modifying global routes or firewalls.

## 2. Windows Native API Flow
```mermaid
flowchart LR
  O["WlanOpenHandle"] --> E["WlanEnumInterfaces"]
  E --> S["WlanScan + Notification"]
  S --> L["WlanGetAvailableNetworkList"]
  L --> P["WlanSetProfile (if authorized)"]
  P --> C["WlanConnect + IP Readiness"]
  C --> B["GetAdaptersAddresses + IP_UNICAST_IF"]
```

- **Adapter enumeration (`NM-01`):** `GetAdaptersAddresses` + `WlanEnumInterfaces` (internal Wi-Fi, USB Wi-Fi, Ethernet, USB tether).
- **Socket binding (`NM-06`):** Bind local source address + `IP_UNICAST_IF` / `IPV6_UNICAST_IF` via `socket2` / `windows-rs`. Always verify actual egress counters; binding alone is not proof of routing.
- **Credentials (`NM-09`):** Delegate to OS-managed Wi-Fi profiles; never log passwords or persist them in SQLite/UI state.
- **State restoration (`NM-08`):** Snapshot app-managed connections before changing them; restore only app-owned changes on exit/cancel.

## 3. Standardized Transfer Modes
- **Smart Auto (default):** Negotiate eligible unmetered paths bilaterally.
- **Turbo:** Aggregate all approved measured paths.
- **Failover / Reliable:** Primary path + seamless reassignment on failure.
- **Eco / Data saver:** Exclude metered/unknown-cost paths.
- **Manual / Custom:** Explicitly selected interfaces, caps, and byte budgets.

## 4. Platform Capability Matrix
| Platform | Approach | Limitation |
|---|---|---|
| Windows 11 (P0) | `windows-rs` Native Wi-Fi, IP Helper, Winsock | Location permission may gate scans; 1 SSID per typical NIC |
| Linux (P1) | NetworkManager D-Bus (`zbus`) | Polkit / NM availability |
| macOS (P1) | CoreWLAN bridge | Privacy authorization & sandbox |
| Android (P2) | `ConnectivityManager`, `Network.bindSocket` | OEM concurrent-STA limits & user prompts |
| iOS (P3) | `NEHotspotConfiguration`, Network framework | No general nearby Wi-Fi scanner |
