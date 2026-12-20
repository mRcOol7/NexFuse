# NexFuse — UI/UX Design Blueprint (Phase 6)

**Implementation Timing:** Deferred until Phase 3 multipath PoC passes.  
**Stack:** Tauri 2 + React + TypeScript + Tailwind CSS / shadcn/ui.

## 1. Visual System
- **Surfaces:** Neutral slate (light & dark themes).
- **Accents:** Indigo primary, cyan network activity, semantic success/warning/error colors.
- **Accessibility (`NFR-06`):** Keyboard navigation, visible focus rings, WCAG AA contrast, ARIA labels; never rely on color alone for status.
- **Rhythm:** 8px spacing scale, system fonts, responsive layout.

## 2. Primary Layout Wireframe
```text
+----------------------------------------------------------------+
| NexFuse             Local mode                 Settings        |
+---------------+------------------------------------------------+
| Dashboard     | Send files / folders                           |
| Send          | [ Select files ] [ Select folder ]             |
| Receive       | Nearby devices: [ Laptop B ] [ Manual IP ]     |
| Transfers     | Mode: [Smart Auto] [Turbo] [Failover] [Eco]    |
| Networks      | Ethernet   reachable   measured throughput     |
| History       | Wi-Fi      reachable   measured throughput     |
| Diagnostics   | USB tether metered     requires opt-in         |
| Settings      | [ Review transfer ]                            |
+---------------+------------------------------------------------+
| Active: unique verified bytes / total | Pause | Cancel         |
+----------------------------------------------------------------+
```

## 3. Core Screens & Honest Telemetry Rules
- **Send / Receive:** Preview manifest, destination volume free space, conflicts, and cost consent before enabling `Accept`.
- **Networks:** Separate OS-connected status from NexFuse-selected transfer eligibility; never display unmeasured link rate as real throughput.
- **Transfers:** Show unique durable bytes, per-path goodput, active chunks, retry count, and idle-path reason ("Optimizing completion time").
- **Diagnostics:** Show firewall/isolation/route hints without disabling system protections.
- **Empty / Error States:** Explicit views for offline, permission denied, insufficient space, single-radio limit, and recoverable pause.
