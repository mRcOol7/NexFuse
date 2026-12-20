# NexFuse — Frontend Architecture (Phase 6.1)

**Stack:** Tauri 2 (`2.13.1`) · React `19` · TypeScript (strict) · Vite `6` · Tailwind CSS `4` · Zustand `5` · Lucide React · Motion · Recharts (reserved for Phase 6.2+)  
**Window Target:** `1280 × 800` default, `960 × 600` minimum, resizable, maximizable, centered  
**Offline Policy:** Zero remote fonts, zero CDNs, zero telemetry/analytics, zero mandatory cloud APIs

## 1. Directory Layout
```text
apps/desktop/
├── src/
│   ├── app/            # App root, MotionConfig provider, 9-route switch router
│   ├── components/
│   │   ├── ui/         # CVA primitives (Button, Badge)
│   │   ├── layout/     # Collapsible Sidebar, Header, AppShell
│   │   ├── common/     # Honest EmptyState
│   │   ├── feedback/   # Structured ErrorBanner
│   │   └── charts/     # Reserved for Phase 6.2+ live telemetry charts
│   ├── features/       # overview, send, receive, transfers, networks, devices, history, settings, diagnostics
│   ├── services/
│   │   ├── ipc/        # Typed Tauri invoke wrapper + error normalization
│   │   ├── events/     # Throttled nexfuse://backend-event subscriber + cleanup
│   │   └── adapters/   # Re-exports for feature modules
│   ├── stores/         # appStore, networkStore, transferStore, deviceStore, settingsStore
│   ├── hooks/          # useBackendEvents root lifecycle hook
│   ├── types/          # Exact TypeScript mirrors of Rust IPC payloads
│   ├── constants/      # Canonical 9-route navigation metadata
│   ├── utils/          # cn(), formatBytes(), formatLinkSpeed(), shortenFingerprint()
│   ├── styles/         # tokens.css (light/dark) + global.css
│   └── tests/          # Vitest + Testing Library unit tests
└── src-tauri/
    ├── capabilities/   # Least-privilege default.json (no shell, no fs escape)
    ├── icons/          # Locally generated NexFuse PNG/ICO assets
    ├── src/
    │   ├── commands/   # 9 read-only + 9 structured UNAVAILABLE Tauri commands
    │   ├── events/     # DesktopEvent enum + EventThrottler
    │   ├── services/   # Bridges to nexfuse-core/platform/network/storage/transfer
    │   ├── state/      # AppState (settings, identity_dir, journal_path — zero secrets)
    │   ├── lib.rs
    │   └── main.rs
    ├── Cargo.toml
    └── tauri.conf.json
```

## 2. Security Controls
- **Least-Privilege Capabilities:** `core:default`, `core:window:allow-minimize`, `core:window:allow-toggle-maximize`, `core:window:allow-close`. Arbitrary shell execution and unrestricted filesystem access are absent.
- **Restrictive CSP:** `default-src 'self'; img-src 'self' data:; style-src 'self' 'unsafe-inline'; font-src 'self' data:; script-src 'self'; connect-src 'self' ipc: http://ipc.localhost`.
- **Zero Secret Exposure:** `get_public_identity` returns only SHA-256 fingerprint and DPAPI protection status. Private keys, session tokens, and Wi-Fi passwords never cross IPC.
- **Honest Unavailable Responses:** Deferred Phase 6.2+ mutations return structured `{ code: "UNAVAILABLE", recoverable: true }` instead of mocked success.

## 3. Registered Tauri IPC Commands (18 total)
- **Active Read-Only (9):** `get_app_info`, `get_platform_capabilities`, `get_app_settings`, `get_public_identity`, `list_network_adapters`, `get_wifi_snapshot`, `get_available_storage`, `list_transfer_history`, `get_active_transfer_status`.
- **Prepared `UNAVAILABLE` (9):** `start_transfer`, `pause_transfer`, `resume_transfer`, `cancel_transfer`, `start_device_discovery`, `start_device_pairing`, `connect_wifi_network`, `select_destination_folder`, `run_storage_preflight`.
