# NexFuse — Product and Technical Blueprint

**Status:** Refined specification; baseline documentation in progress, not yet implemented or benchmarked.  
**Tagline:** Connect more. Transfer faster.  
**Target:** Windows 11 x86-64 first; universal cross-platform protocol and modular platform adapters from day one; see sections 21–25.  
**Architecture:** Modular Monolith + Hexagonal Architecture (ports and adapters).  
**Budget policy:** ₹0 mandatory software or hosted infrastructure spend for LAN MVP; zero internet dependency for LAN functionality; see sections 16–20.  
**SDLC policy:** Risk-driven Hybrid Agile–Spiral with DevSecOps and verification gates; see sections 26–35.  

### Confirmed Technical Decisions (Authoritative Baseline)

| Decision | Confirmed Baseline |
|---|---|
| Project name | NexFuse (trademark check remains a pre-release item) |
| Default development port | `45870` (configurable) |
| Default logical chunk size | `4 MiB` |
| Small-file threshold | `64 KiB` |
| Maximum batch payload | `1 MiB` |
| Initial in-flight chunks per path | `4` (subject to global credits) |
| Global payload buffer budget | `64 MiB` per process (configurable) |
| Database | SQLite using `rusqlite` |
| Language & runtime | Rust stable + Tokio |
| Transport | TCP + TLS using `rustls` (QUIC optional later) |
| Integrity verification | BLAKE3 |
| Desktop & frontend | Tauri 2 + React + TypeScript |
| Architecture style | Modular Monolith + Hexagonal Architecture |
| Initial platform | Windows 11 x86-64 (Windows 10 22H2 legacy compatibility target) |
| Scheduling | FIFO baseline followed by adaptive byte-based DRR |
| Network selection | Smart Auto by default (bilateral endpoint consent) |
| Mandatory infrastructure budget | ₹0 (zero internet dependency for LAN) |

> **Resolution note:** Where earlier sections referenced 8 MiB chunks, `sqlx`, or extra standalone crates (`nexfuse-network-manager`, `nexfuse-discovery`, `nexfuse-pairing`), those entries have been reconciled to the confirmed baseline and consolidated workspace in §7. See the **Changelog** at the end of this document.

## 1. Product vision

Build an offline-first, Rust-powered file migration application for gamers, developers, video editors and IT users. Combine LocalSend-style discovery with persistent resumable transfers, incremental copying and application-level bandwidth aggregation. The defining feature is transferring chunks of one file concurrently over independent Ethernet, Wi-Fi, hotspot and USB-tethered paths.

## 2. Reference projects and differentiation

| Project | Reference | Lesson |
|---|---|---|
| Net-Merge | https://github.com/net-merge/net-merge | Network adapter detection, connection distribution, health and bandwidth management |
| LocalSend | https://github.com/localsend/localsend | Local discovery, receiver approval and encrypted sharing |
| Syncthing | https://github.com/syncthing/syncthing | Block-based synchronization and verification |
| RQuickShare | https://github.com/Martichou/rquickshare | Rust desktop sharing |
| Sendme | https://github.com/n0-computer/sendme | Rust peer-to-peer transfer |
| Speedify | https://speedify.com/ | Connection bonding concepts |
| OpenMPTCProuter | https://github.com/Ysurac/openmptcprouter | Multipath routing concepts |
| TeraCopy / Robocopy / IDM | Product references | Verification, migration and parallel chunks |

Net-Merge distributes separate network connections across adapters; its documented approach does not stripe an individual TCP connection. NexFuse instead controls both file-transfer endpoints and can stripe one logical file across multiple independent connections. Net-Merge is a Go reference, not a required dependency. Review its MIT license and dependency licenses before reusing code. Prior repository-reported benchmark: 121 Mbps fastest single path versus 232–303 Mbps aggregate across nine downloads; not independently verified and not a NexFuse benchmark.

| Capability | LocalSend | Net-Merge | NexFuse target |
|---|---|---|---|
| Local file sharing | Core | Not core | Yes |
| System-wide internet aggregation | Not core | Core | Deferred |
| Single-file multipath scheduling | Not confirmed | No dedicated file engine | Core |
| Persistent chunk resume | Current support not verified | Not core | Core |
| Incremental folder copying | Current support not verified | Not core | Yes |
| Game/developer migration | Not specialized | Not core | Yes |

Competitor feature status must be rechecked before publishing marketing claims. Rust alone does not guarantee superior speed.

## 3. Feature scope

- Send/receive files and folders, drag and drop, manual IP and automatic discovery.
- Receiver approval, authenticated pairing, encrypted transport, integrity verification.
- Live per-path and aggregate throughput, ETA, transfer history, queue, pause/cancel/resume.
- Persistent recovery after network loss, application restart or PC reboot.
- Smart duplicate detection, incremental copy, conflict preview and explicit overwrite approval.
- Large game folder migration (100–500 GB target), launcher detection and verification guidance; no promise of migrating DRM or protected installations.
- Developer migration presets for React Native, Android, Flutter and other projects; preview exclusions such as node_modules, build and .gradle. Preserve source, lockfiles and configuration; never silently omit signing keys or secrets, and require explicit approval to transfer them.
- Network diagnostics, route testing, disk space checks and optional portable Windows release.
- Later: QR pairing, browser receiving, clipboard sharing, scheduled backups, folder synchronization, mobile apps and optional internet relay.

## 4. Multipath networking

| Combination | Requirements |
|---|---|
| Wi-Fi + Ethernet | Both peers reachable over both paths |
| Multiple Wi-Fi networks/hotspots | Usually multiple physical Wi-Fi adapters at each relevant endpoint |
| USB tethering + Wi-Fi/Ethernet | OS support and a reachable peer route |
| Multiple USB-tethered phones | Driver support, distinct reachable routes |
| 4G/5G internet + broadband | Reachable public endpoints, NAT traversal or relay; explicit metered-data consent |

A hotspot is not automatically a usable end-to-end path. Client isolation, overlapping subnets, NAT, routing and firewall restrictions can prevent connectivity. A single Wi-Fi adapter usually cannot join multiple independent networks simultaneously. Local hotspot traffic need not use cellular data if routed locally; internet relay traffic does consume data. Default to LAN-only and never silently use mobile internet.

### Modes (Standardized Across All Sections)

- **Smart Auto (default):** Both endpoints negotiate eligible, approved, unmetered paths and adapt automatically.
- **Turbo:** Aggregate all approved, measured paths (metered paths still require explicit consent).
- **Failover / Reliable:** Prefer the primary path and reassign unfinished chunks seamlessly when paths fail.
- **Eco / Data saver:** Exclude metered or unknown-cost paths by default and minimize overhead.
- **Manual / Custom:** Use only explicitly selected interfaces, bandwidth caps, and cellular byte budgets.

### Architecture

```mermaid
flowchart TD
 A[File manifest] --> B[Chunk scheduler]
 B --> C[Ethernet worker]
 B --> D[Wi-Fi worker]
 B --> E[Hotspot worker]
 B --> F[USB tether worker]
 C --> G[Authenticated receiver]
 D --> G
 E --> G
 F --> G
 G --> H[Verify chunks and write by offset]
 H --> I[Persistent completion journal]
 I --> J[Final verification and atomic publish]
```

Use independent authenticated TCP/TLS sessions initially. Bind outgoing sockets to the selected source address and, where necessary, interface-specific OS socket options. Enumerate adapters, IP addresses, interface indices and route metrics; probe each sender/receiver address pair and verify actual egress. On Windows investigate IP_UNICAST_IF/IPV6_UNICAST_IF and IP Helper APIs. Source-address binding alone is not proof of correct routing. Do not change global routes, install a virtual adapter or require administrator privileges for the initial engine. QUIC is an optional later transport; ordinary QUIC does not automatically provide multipath aggregation.

## 5. Transfer protocol and scheduler

1. Discover peers using mDNS or UDP multicast; manual IP fallback. Advertise protocol version and endpoint candidates, not secrets.
2. Pair using a verified short authentication code or certificate fingerprint. Authenticate every subsequent path to the same peer and transfer session.
3. Exchange a manifest: transfer ID, relative paths, file sizes, chunk sizes, hashes and metadata. Receiver approves destination and checks capacity.
4. Default to `4 MiB` logical chunks (configurable; shorter final chunk, zero chunks for empty files); use bounded streaming buffers (`64 MiB` global payload budget, initial `4` in-flight chunks per path) rather than loading entire files into RAM. Assign each chunk a file ID, index, offset, length and BLAKE3 digest.
5. Run concurrent workers on independently verified paths. Faster workers pull more chunks from a shared queue. Track throughput, RTT, failure rate, in-flight bytes and metered usage. Use adaptive concurrency and backpressure.
6. Receiver validates lengths and hashes, writes to a temporary file by offset, and acknowledges durable completion. Persist verified chunk state in SQLite; reconcile journal and disk on restart.
7. On timeout or disconnection, requeue unacknowledged chunks. Make retries idempotent; reject conflicting duplicate chunks. Re-probe paths when adapters appear/disappear.
8. Verify final file digest and size, then atomically publish the completed file where supported. Keep partial files recoverable; cancellation must offer cleanup.

Suggested protocol messages: HELLO, PAIR, MANIFEST, ACCEPT, PATH_JOIN, CHUNK, ACK, STATUS, PAUSE, RESUME, CANCEL, COMPLETE, ERROR. Version the protocol; enforce size limits and authenticated session tokens. Do not treat this sketch as a finalized wire specification.

## 6. Technology stack

| Layer | Choice |
|---|---|
| Core | Rust stable, Cargo workspace |
| Async runtime | Tokio |
| Sockets | socket2, if-addrs, windows crate |
| Transport | TCP + rustls initially; optional Quinn/QUIC later |
| Discovery | mdns-sd or UDP multicast |
| Integrity | BLAKE3 |
| Serialization | Serde |
| State | SQLite via `rusqlite` (bundled) |
| Folder traversal | walkdir |
| Diagnostics | tracing |
| CLI | clap |
| Desktop | Tauri 2, React, TypeScript, Tailwind/shadcn |
| Optional HTTP API | Axum/Reqwest, only if needed |
| Packaging | NSIS/MSI; signed releases where feasible |

## 7. Workspace layout

```text
nexfuse/
  Cargo.toml
  crates/
    nexfuse-core/src/       # shared types, config, errors, protocol, ports/traits, BLAKE3 helpers
    nexfuse-platform/src/   # OS-specific adapters (windows, linux, macos, android, ios) and capabilities
    nexfuse-network/src/    # adapters, native connection manager, routes, probes, binding, path health
    nexfuse-storage/src/    # volumes, destination preflight, manifests, rusqlite journal, safe staging writes
    nexfuse-turbo/src/      # chunker, batcher, FIFO/DRR scheduler, work stealing, multipath, resume
    nexfuse-transfer/src/   # discovery, pairing, session control, TLS transport, sender, receiver
    nexfuse-cli/src/        # headless sender/receiver, diagnostics and benchmark commands
  apps/desktop/             # deferred until multipath PoC passes (Phase 6)
    src/                    # React + TypeScript UI
    src-tauri/              # Tauri 2 commands and events
  tests/
  benchmarks/
  docs/
  README.md
```

This consolidated 7-crate Cargo workspace supersedes the earlier standalone crate names mentioned in §38 (`nexfuse-network-manager` → `nexfuse-network`) and §44 (`nexfuse-discovery`, `nexfuse-pairing` → modules inside `nexfuse-transfer`). Split crates further only when measurable compile-time, reuse, or security boundaries justify it.

## 8. Desktop UI

Pages: Send, Receive, Turbo/Networks, Transfers, History, Migration, Diagnostics, Settings. Dashboard shows nearby devices, drag/drop, active transfer progress, total speed, ETA and per-interface status. Turbo page allows path selection, measured speeds, metered-data approval and caps. Transfer manager supports queue, pause, resume, cancel and errors. Migration page previews files and exclusions. Keep UI responsive via bounded progress events; no secrets in logs.

## 9. Security and reliability

- TLS with verified peer identity; never disable certificate validation as a shortcut.
- Receiver approval and scoped session credentials; reject unauthorized path joins and replayed requests.
- Reject absolute paths, traversal, unsafe symlinks/reparse points, Windows reserved names and case collisions. Ensure writes remain within approved destination.
- Bound manifests, chunk sizes, connections, disk allocation and memory; handle malicious peers and malformed messages.
- Default to private-network firewall rules only; explain blocked ports rather than disabling the firewall.
- Explicit overwrite/conflict policy, disk-full recovery, source-change detection, and safe temporary-file cleanup.
- No automatic internet exposure, telemetry or cellular usage by default. Protect stored credentials using OS facilities.

## 10. Performance targets and benchmark plan

Illustrative independent paths: Ethernet 110 MB/s + Wi-Fi 65 MB/s + hotspot 25 MB/s + USB 15 MB/s = ideal 215 MB/s. An 80 GB file would take about 12m 7s at 110 MB/s versus 6m 12s at 215 MB/s. These are theoretical decimal-unit calculations, not guaranteed speeds. Shared radios, switch/router limits, SSD throughput, CPU and protocol overhead reduce achievable rates.

Test on the old laptop and Acer Nitro V16. Connect both through Ethernet and home Wi-Fi with distinct reachable subnets; avoid changing existing network settings unnecessarily. Measure each path alone, then both together using the same dataset and encryption settings. Use iperf3 as an optional baseline, plus real file transfers. Record median of at least three runs, per-path throughput, CPU, memory, disk I/O, retransmissions, total time and final hashes. Test 1 GB, 10 GB, 100 GB and many small files. Disconnect one path mid-transfer, reconnect it, restart both applications, simulate disk full, and test overlapping subnets and firewall blocks. Compare against LocalSend under equivalent conditions. Publish results even if aggregation provides no improvement.

Acceptance: verified data equality, bounded memory independent of file size, no retransmission of durably verified chunks after restart, no unauthorized writes, and demonstrable aggregate improvement on independent paths before claiming faster transfer.

## 11. Development roadmap

| Phase | Deliverable / exit criterion |
|---|---|
| 0 | Install toolchain; verify two-laptop connectivity and baseline |
| 1 | CLI single-path transfer with streaming and hash verification |
| 2 | Chunk protocol, temporary files and authenticated TLS |
| 3 | Two simultaneous bound paths; prove actual traffic on each |
| 4 | Adaptive scheduling, failover, path discovery and metered limits |
| 5 | Persistent resume, folders, incremental copying and security tests |
| 6 | Tauri desktop UI, pairing, history and diagnostics |
| 7 | Game/developer migration, installer and benchmark release |
| 8 | Additional hotspots/USB adapters, cross-platform support |
| 9 | Optional remote internet bonding/relay, separately designed and consented |

Do not start with system-wide network bonding. First prove application-level multipath on Windows. No fixed delivery dates are assumed.

## 12. Getting started on Windows

Install Rust from https://rustup.rs/, Microsoft C++ Build Tools, WebView2 and a supported Node.js LTS. See https://v2.tauri.app/start/prerequisites/. Use CMD and npm.cmd if PowerShell blocks npm.ps1; do not bypass organizational security policies.

```cmd
rustc --version
cargo --version
node --version
npm.cmd --version
cargo check --workspace
cargo test --workspace
cargo run -p nexfuse-cli -- --help
```

Later, scaffold the desktop app in the workspace:

```cmd
npm.cmd create tauri-app@latest
```

Choose React, TypeScript and npm. From the generated app directory run `npm.cmd install` and `npm.cmd run tauri dev`.

Useful diagnostics (CMD):

```cmd
ipconfig /all
route print
netsh wlan show interfaces
powershell -NoProfile -Command "Get-NetAdapter"
powershell -NoProfile -Command "Test-NetConnection RECEIVER_IP -Port 45870"
```

`45870` is the confirmed configurable default development port (not an IANA-assigned port). Replace `RECEIVER_IP` with the actual peer address. NexFuse does not need SMB port 445 but still requires its own reachable port.

## 13. Learning resources

- Rust Book: https://doc.rust-lang.org/book/
- Tokio: https://tokio.rs/
- Tauri: https://tauri.app/
- Rustls: https://github.com/rustls/rustls
- Quinn: https://github.com/quinn-rs/quinn
- BLAKE3: https://github.com/BLAKE3-team/BLAKE3
- Multipath TCP: https://www.mptcp.dev/
- Linux MPTCP: https://www.kernel.org/doc/html/latest/networking/mptcp.html

## 14. Instructions for an AI coding agent

Treat this document as a proposed specification. Follow the zero-cost policy in sections 16–20; obtain explicit approval before any billable service, purchase, paid API, or metered internet transfer. Start with phases 0–1 only. Inspect the existing repository and toolchain before editing. Create a Cargo workspace and CLI with explicit send/receive commands, streaming I/O, tests and clear errors. Keep the transport interface extensible for multiple paths. Follow the platform capability contracts and release gates in sections 21–25; do not claim support for untested devices. Do not claim a feature works until tested; report commands, results and blockers. Do not alter firewall rules, global routing, install drivers or use cellular data without explicit approval. Add authenticated encryption before exposing transfers to untrusted networks. After each phase, update README, tests and a progress log; stop at the acceptance gate before expanding scope.

## 15. Open decisions

Confirmed baseline decisions are locked in the **Confirmed Technical Decisions** table at the top of this specification (project name `NexFuse`, default port `45870`, `4 MiB` chunks, `64 KiB` small-file threshold, `1 MiB` batch payload, `4` in-flight chunks/path, `64 MiB` buffer budget, `rusqlite`, Rust stable + Tokio + `rustls` + BLAKE3, Tauri 2 + React + TypeScript, Modular Monolith + Hexagonal Architecture, Windows 11 x86-64 first, FIFO → DRR scheduling, Smart Auto default mode, ₹0 mandatory budget).

Remaining pre-release / later-phase decisions:
- Trademark and repository name availability before public release.
- Exact binary wire framing details (validated via `docs/03-design/protocol.md` and Phase 2 prototype).
- Open-source license selection for original NexFuse code (e.g., MIT/Apache-2.0 dual license).
- Public installer trusted code-signing route (SignPath eligibility vs. commercial signing).
- Competitor feature re-audit prior to publishing marketing claims.


## 16. Zero-cost development policy

- Target ₹0 additional software and recurring infrastructure cost for the Windows LAN MVP, assuming existing hardware, internet access and self-development. Electricity, time, existing subscriptions and hardware are not free in absolute terms.
- Prefer free and open-source dependencies. Audit licenses and notices before distribution; free-to-use services are not necessarily open source.
- No mandatory cloud account, paid API, hosted database, analytics, relay, or subscription for LAN transfers, discovery, encryption, resume, migration or diagnostics.
- Never automatically enable paid plans, purchase hardware, or consume metered cellular internet. Obtain explicit user approval, show estimated cost and enforce limits first.
- Keep optional remote services disabled by default. Local operation must remain functional without internet access.
- Free tiers, regional eligibility, quotas and prices can change. Verify official terms before release; do not treat estimates below as quotes.

## 17. Free and paid alternatives

| Requirement | Preferred free option | Optional paid alternative |
|---|---|---|
| Language and desktop | Rust, Tauri 2, React, TypeScript | None needed |
| UI and design | Tailwind, shadcn/ui, Penpot, Figma free tier | Premium UI kits, Figma paid |
| Editor | VS Code + rust-analyzer | RustRover commercial |
| Database | SQLite + `rusqlite` (bundled) | Managed PostgreSQL (remote only) |
| Networking | Tokio, Socket2, if-addrs, windows-rs, mdns-sd | None needed |
| Transport and security | Rustls, Quinn, BLAKE3 | None needed |
| HTTP and serialization | Axum, Reqwest, Serde | None needed |
| File operations | WalkDir, Rayon, Zstd (optional) | None needed |
| Monitoring and tests | sysinfo, tracing, Criterion, Wireshark, iPerf3 | Commercial monitoring tools |
| API testing | Bruno | Postman paid |
| Source control and CI | Git, GitHub Free, local builds, Actions within quotas | Paid CI or GitHub plans |
| Installer | Tauri NSIS/MSI tooling | Advanced Installer |
| AI assistance | Local models + Continue, subject to hardware | Optional paid coding assistant |
| Documentation | VitePress or MkDocs, GitHub Pages | GitBook paid |
| Website | Cloudflare Pages free subdomain | Custom domain, paid hosting |
| Downloads | GitHub Releases within limits | CDN hosting |
| Updates | Tauri Updater + signed release artifacts | Managed update service |
| Support | GitHub Issues and Discussions | Paid helpdesk |

Official references: https://tauri.app/ ; https://github.com/pricing ; https://developers.cloudflare.com/pages/platform/limits/ ; https://v2.tauri.app/plugin/updater/ ; https://www.wireshark.org/ ; https://software.es.net/iperf/ . Cloudflare Pages free limits previously discussed: 500 builds/month and 25 MiB per asset; recheck before launch. Use Releases for large installers. Updater signing is distinct from Windows trusted executable signing; protect signing keys and never commit them.

### Distribution and trusted signing

| Platform / method | Free route | Potential paid route |
|---|---|---|
| Windows development | Unsigned or locally trusted self-signed builds | None required for internal testing |
| Windows public | SignPath Foundation if approved; Store-managed signing for eligible MSIX packages | Commercial signing; indicative $150–300/year OV, $400+/year EV; Azure Artifact Signing from about $9.99/month where eligible |
| Linux | AppImage, Flatpak, GitHub | Optional commercial distribution |
| Android | APK via GitHub, F-Droid if eligible | Google Play registration typically $25 once |
| macOS/iOS | Local development/testing subject to platform restrictions | Apple Developer Program typically $99/year |
| Web | Cloudflare Pages free tier | Custom hosting/domain |

Unsigned/self-signed Windows releases may trigger SmartScreen or Smart App Control; do not advise disabling protections. Store signing does not automatically sign independently distributed installers. Check India eligibility and packaging requirements before committing to a provider. Sources to verify: https://signpath.org/ ; https://partner.microsoft.com/dashboard ; https://azure.microsoft.com/en-us/pricing/details/artifact-signing/ ; https://developer.apple.com/programs/ ; https://support.google.com/googleplay/android-developer/ .

## 18. Optional remote internet transfer economics

LAN transfers, including local phone hotspot traffic where peer communication is allowed, do not require a relay or cellular internet. Actual 4G/5G internet transfers consume data and need separate approval. Do not confuse local tethering with internet bonding.

| Requirement | Free/self-hosted option | Paid/conditional option |
|---|---|---|
| Direct P2P and NAT traversal | Iroh, libp2p, STUN | Managed connectivity |
| Relay | Self-hosted coturn or compatible protocol relay | VPS or managed relay |
| VPN / mesh | WireGuard, Headscale, Tailscale personal tier subject to terms | Paid mesh plan |
| Coordination | Self-hosted service, Cloudflare Workers within quotas | Paid compute |
| Server | Existing reachable machine, Oracle Cloud free tier if available | Hetzner, DigitalOcean or equivalent VPS |

Free software does not eliminate hosting, public reachability or bandwidth costs. STUN cannot guarantee direct connectivity; TURN is protocol-specific and is not automatically compatible with the NexFuse transport. Validate transport compatibility and service terms before selection. References: https://iroh.computer/ ; https://libp2p.io/ ; https://github.com/coturn/coturn ; https://www.wireguard.com/ ; https://tailscale.com/pricing ; https://developers.cloudflare.com/workers/platform/pricing/ .

Monthly relay egress estimate (GB) = active users × GB transferred per user × relayed fraction. Estimated bandwidth charge = relay egress × price per GB, plus compute, taxes and any other billed traffic, less applicable allowances. Example: 100 users × 20 GB × 10% = 200 GB; at illustrative ₹2/GB, ₹400/month before other charges. At 1,000 users each relaying 100 GB, outgoing traffic is 100 TB. Never promise unlimited free hosted relay traffic. Prefer direct paths, opt-in relays, quotas, hard spending limits where supported, and graceful refusal when limits are reached.

## 19. Budget and optional hardware (INR planning estimates)

| Item | Zero-budget MVP | Optional expense |
|---|---:|---:|
| Development tools, libraries, local DB | ₹0 | Not required |
| Website, releases, local transfers | ₹0 within applicable limits | Optional hosting |
| Existing laptops, router, phones, cables | ₹0 additional | Replacement not included |
| Cat6 cable | Existing cable | ₹150–300 |
| USB Wi-Fi adapter | Existing interfaces | ₹400–1,500 |
| USB Gigabit Ethernet adapter | Existing interfaces | ₹500–1,500 |
| 2.5 GbE adapter | Not required | ₹1,500–3,500 |
| Multi-gigabit switch | Not required | ₹3,000–10,000 |
| Custom domain | Free subdomain | ₹800–1,500/year |
| Trusted Windows signing | ₹0 if eligible | ₹15,000–30,000/year indicative OV budget |
| Remote server | Disabled | ₹400–1,500/month initially, bandwidth extra |

Target initial software spend and recurring LAN infrastructure spend: ₹0. Hardware may be necessary if existing adapters cannot provide independent paths. Prices are illustrative, not verified retail quotes or guaranteed offers; taxes and exchange rates may vary.

## 20. Optional monetization and release gates

Keep core LAN transfer, multipath aggregation, encryption, resume, verification and diagnostics free. Possible future offerings (not approved pricing): Community ₹0; Pro ₹499 one-time for migration automation, scheduled backup and advanced synchronization; Cloud ₹199/month for metered relay and remote management; Business custom pricing for deployment, audit and support. Validate demand, costs, licensing, taxes, payment processing fees and payout eligibility before implementing. Donations through GitHub Sponsors, Ko-fi or similar services are optional and subject to regional eligibility. Do not introduce payment processing in the MVP.

### Acceptance checklist for every development phase

- [ ] Core features work without cloud credentials or paid APIs.
- [ ] LAN traffic remains local; metered internet paths are opt-in with limits.
- [ ] New dependencies have documented licenses and no mandatory paid service.
- [ ] CI, hosting and release quotas are documented; local builds remain possible.
- [ ] No paid service or hardware purchase without explicit approval.
- [ ] Any future relay has traffic accounting, quotas and a cost-control plan.
- [ ] Public release signing and platform eligibility are verified before distribution.

The financial plan is based on the preceding research discussion, not a fresh price audit. All paid features and pricing are optional proposals; no services have been purchased or configured.


## 21. Operating system and device compatibility

All entries are proposed targets, not implemented or certified support. Tauri portability does not guarantee identical networking capabilities. Use supported OS releases for production; Windows 10 22H2 and older macOS/mobile versions are legacy compatibility targets only where security and toolchain support permit.

| OS / device | Initial minimum target | LAN transfer | Multipath target | Priority |
|---|---|---|---|---|
| Windows PC / laptop | Windows 11; Windows 10 22H2 legacy | Yes | Full, subject to reachable paths | P0 |
| Linux PC / Steam Deck | Ubuntu 22.04+ or equivalent | Yes | Full, subject to OS permissions | P1 |
| MacBook / Mac mini / iMac | macOS 12+ compatibility target | Yes | Conditional on interface binding | P1 |
| Android phone / tablet | Android 10+ | Yes | Conditional on device and OS policies | P2 |
| Raspberry Pi / NAS / Linux server | Supported ARM64 or x86-64 Linux | CLI/headless | Conditional on hardware | P2 |
| iPhone / iPad | iOS / iPadOS 16+ compatibility target | Yes | Restricted; single-path fallback | P3 |
| ChromeOS | Supported Linux environment | Conditional | Limited by virtual networking | P3 |
| Modern browser | Current supported browsers | Local companion | No direct physical adapter control | P3 |

Cross-device transfers must use the same versioned wire protocol, authenticated peer identity, chunk manifest and integrity rules. Target Windows ↔ Linux ↔ macOS ↔ Android ↔ iOS and headless peers without a mandatory server. Browser companion requires a reachable host and browser-compatible authenticated transport; it is not a native bonding endpoint.

## 22. Network capability matrix and platform adapters

| Network path | Windows | Linux | macOS | Android | iOS/iPadOS |
|---|---|---|---|---|---|
| Wi-Fi | Target | Target | Target | Target | Target |
| Ethernet | Target | Target | Target | Adapter dependent | Adapter dependent |
| Wi-Fi + Ethernet | Target | Target | Conditional | Conditional | Restricted |
| Wi-Fi + cellular | Via modem/tether | Via modem/tether | Via modem/tether | Conditional | Restricted |
| Multiple Wi-Fi adapters | Target | Target | Conditional | Limited | Limited |
| Multiple USB-tethered phones | Conditional | Conditional | Conditional | Limited | Limited |
| Automatic failover | Target | Target | Target | Conditional | Conditional |

- Windows: enumerate interfaces and routes with Windows networking APIs; bind sockets to the intended local address/interface and verify actual path usage. Avoid global route changes and administrator requirements where possible.
- Linux: enumerate addresses/routes and use appropriate socket binding; some interface-specific operations may require privileges. Do not assume root access.
- macOS: use native interface-aware networking APIs where needed; test Intel and Apple Silicon separately.
- Android: use ConnectivityManager and Network.bindSocket through a native bridge when required; handle network callbacks, permissions, scoped storage and foreground service restrictions. Do not assume all OEMs permit concurrent cellular and Wi-Fi paths.
- iOS/iPadOS: use permitted Network framework capabilities, local network privacy permissions and supported background execution. Do not promise arbitrary interface bonding or uninterrupted background transfers.
- Browser: no raw TCP/UDP sockets or arbitrary NIC binding; use a constrained web companion protocol.

All paths require end-to-end reachability and authentication. Multiple interfaces may share a physical bottleneck. Hotspots may isolate clients. Cellular internet is metered and must be explicitly enabled with limits. Detect capabilities at runtime, display unavailable features honestly, and fall back to a single verified path. No OS bypasses or unsupported private APIs.

## 23. CPU architectures, packages and build environments

| Target | Architecture | Distribution format | Build environment |
|---|---|---|---|
| Windows | x86-64 first; ARM64 later | NSIS .exe, .msi; portable build if validated | Windows / CI |
| Linux / Steam Deck | x86-64; ARM64 later | .deb, .rpm, AppImage | Linux / VM / CI |
| macOS | ARM64 and x86-64 | .app, .dmg | macOS / Xcode tools |
| Android | ARM64 first; ARMv7 optional | .apk, .aab | Windows/Linux/macOS + Android SDK/NDK |
| iOS / iPadOS | ARM64 | .ipa via authorized signing/distribution | macOS + Xcode |
| Raspberry Pi | ARM64 | CLI binary, .deb | Linux or validated cross-compilation |
| NAS / server | x86-64, ARM64 | CLI binary or Docker image | Linux / CI |
| Browser | Architecture independent | Local web interface | Standard web toolchain |

32-bit Windows is out of initial scope. Validate dependencies, native libraries, WebView requirements, signing and installer behavior per target. WSL can help develop Linux builds but does not substitute for physical network testing. Apple native builds require a macOS environment. Free distribution options and signing limitations remain governed by sections 16–20; public Apple mobile distribution generally requires paid enrollment unless an applicable exception exists. No purchases or paid enrollment without approval.

## 24. Cross-platform implementation and rollout

Keep the existing workspace in section 7. Add a shared protocol/core crate if needed and isolate OS-specific code inside nexfuse-platform (windows, linux, macos, android, ios modules with conditional compilation). Keep the transfer scheduler, manifest, resume journal, crypto and integrity logic platform independent. Add mobile and web companion applications only when their platform phases begin; reuse the CLI for headless deployments.

This rollout expands phase 8 of section 11; it does not replace the initial Windows proof-of-concept gates.

1. Windows x86-64: prove single-file Wi-Fi + Ethernet transfer, resume and secure installer.
2. Linux x86-64: verify cross-OS protocol interoperability and interface binding; include Steam Deck testing when hardware is available.
3. macOS Intel and Apple Silicon: validate interface selection, permissions and packaging.
4. Android ARM64: validate Wi-Fi, file picker, lifecycle, and optional concurrent network paths.
5. Headless Linux ARM64/x86-64: Raspberry Pi, NAS and server CLI; optional container with documented networking and storage permissions.
6. iOS/iPadOS: secure basic transfers first; capability-based multipath only if supported.
7. Browser companion and optional ChromeOS compatibility.

Remote internet bonding remains a separate optional phase subject to the zero-cost policy and metered-data consent.

## 25. Compatibility acceptance tests and official references

- [ ] Record OS version, CPU architecture, device, adapter, driver, app build and test result.
- [ ] Verify installation, launch, discovery/manual IP, pairing, send/receive and hash verification on each claimed platform.
- [ ] Verify cross-OS filenames, Unicode, case sensitivity, path traversal defenses, storage permissions and large files.
- [ ] Measure each path independently and concurrently; verify traffic on intended interfaces and report shared bottlenecks.
- [ ] Disconnect a path, restart an app/device, and verify safe recovery and persistent resume.
- [ ] Test metered-network consent, data limits, firewall handling and single-path fallback.
- [ ] Test mobile foreground/background transitions, permission denial and interrupted transfers.
- [ ] Verify packaging, signing, update compatibility and free distribution eligibility before public release.
- [ ] Mark each platform experimental, tested or unsupported based on evidence; never infer support solely from successful compilation.

Official implementation references (verify current requirements before building):

- Tauri prerequisites: https://v2.tauri.app/start/prerequisites/
- Tauri distribution: https://v2.tauri.app/distribute/
- Rust platform support: https://doc.rust-lang.org/rustc/platform-support.html
- Android ConnectivityManager: https://developer.android.com/reference/android/net/ConnectivityManager
- Android Network: https://developer.android.com/reference/android/net/Network
- Apple Network framework: https://developer.apple.com/documentation/network
- Windows IP Helper: https://learn.microsoft.com/en-us/windows/win32/iphlp/ip-helper-start-page

Compatibility targets are design decisions based on the preceding discussion, not a fresh device certification or benchmark. Recheck minimum OS versions against selected dependency versions and security support before release.

## 26. SDLC governance — Hybrid Agile–Spiral with DevSecOps

Adopt a tailored risk-driven iterative lifecycle, not a claim of formal certification. Spiral cycles resolve uncertain networking and security risks; Agile delivers small working increments; V-model traceability links requirements to verification; DevSecOps embeds security and release checks. This governance overlays the existing implementation phases in section 11 rather than replacing them. All gates are proposed and currently unpassed.

```mermaid
flowchart TD
 A[Planning and feasibility] --> B[Requirements and acceptance criteria]
 B --> C[Risk analysis and design]
 C --> D[Technical prototype]
 D --> E{Risk and design gate passed?}
 E -->|No| C
 E -->|Yes| F[Implement small increment]
 F --> G[Verify and validate]
 G --> H{Acceptance gate passed?}
 H -->|No| C
 H -->|Yes| I[Review and release candidate]
 I --> J[Maintenance and feedback]
 J --> B
```

| Lifecycle stage | Required artifact | Exit gate |
|---|---|---|
| Feasibility | Project charter, cost policy, risk register | Scope and hardware constraints accepted |
| Requirements | SRS, use cases, prioritized backlog | Testable requirements approved |
| Design | HLD, LLD, protocol, data model, UI wireframes, threat model | Interfaces and risks reviewed |
| Prototype | CLI experiments and reproducible benchmarks | Independent path usage demonstrated |
| Implementation | Code, unit tests, ADRs, reviewed changes | Build and checks pass |
| Verification | Test report, traceability matrix, security findings | Release-blocking defects resolved |
| Deployment | Installer, checksums, release notes, rollback plan | Clean-machine installation and upgrade verified |
| Maintenance | Issue triage, regression tests, incident and update plan | Feedback enters next iteration |

Use one-week iterations initially (adjust to actual capacity). Maintain a prioritized GitHub Issues backlog; review at the end of each iteration. Owner approves scope, paid services, security exceptions and release decisions. AI coding agents may propose decisions but must not fabricate approvals or test results.

## 27. Software requirements specification (SRS)

Actors: sender, receiver, local device owner, optional administrator for narrowly scoped firewall setup. No account or cloud service is required for LAN use.

| ID | Requirement | Acceptance criterion | Priority |
|---|---|---|---|
| FR-01 | Discover peers or connect by IP | Two reachable devices can establish a session without cloud | P0 |
| FR-02 | Authenticated encrypted transfer | Untrusted peer cannot silently initiate an accepted transfer | P0 |
| FR-03 | Stream files and folders | Received bytes and relative paths match approved manifest | P0 |
| FR-04 | Concurrent independent paths | One file uses two verified interface-bound connections concurrently | P0 |
| FR-05 | Failover | Disconnect one path; unfinished chunks are reassigned without corruption | P0 |
| FR-06 | Persistent resume | Restart both endpoints; verified durable chunks are not retransmitted | P1 |
| FR-07 | Metered consent | No cellular/internet path used without explicit approval | P0 |
| FR-08 | Incremental transfer | Identical verified files skipped; conflicts require explicit policy | P1 |
| FR-09 | Migration profiles | Preview exclusions and destination before transfer | P2 |
| FR-10 | Diagnostics | Show reachable paths, throughput and actionable failures | P1 |
| NFR-01 | Integrity | Final hash equals source manifest; corrupt data never published | P0 |
| NFR-02 | Bounded resources | Memory does not grow linearly with file size; measure against section 10 | P0 |
| NFR-03 | Performance | Compare aggregate against fastest single path under controlled conditions | P0 |
| NFR-04 | Privacy and cost | LAN transfer works offline with no mandatory telemetry or paid service | P0 |
| NFR-05 | Portability | Shared protocol, capability negotiation and platform adapter boundary | P1 |
| NFR-06 | Accessibility | Keyboard navigation, visible focus, readable contrast, screen-reader labels | P1 |

Use case UC-01: sender selects files, discovers receiver, verifies identity, previews paths and costs, receiver approves manifest and destination, transfer runs, receiver verifies and publishes files, both show result. Alternate flows: permission denied, insufficient space, peer unavailable, path failure, hash mismatch, source changed, cancel and resume. Never silently overwrite files or bypass OS permissions.

## 28. High-level design (HLD) — system and deployment blueprints

```mermaid
flowchart LR
 subgraph Sender
 UI[Tauri React UI] --> CMD[Typed IPC commands]
 CMD --> CORE[Transfer orchestration]
 CORE --> S[Adaptive scheduler]
 CORE --> DB[(SQLite state)]
 S --> A[Platform adapter]
 end
 subgraph Receiver
 B[Authenticated listeners] --> V[Chunk validation]
 V --> W[Staging writer]
 W --> F[Final verification and publish]
 V --> R[(Durable receipt state)]
 end
 A -->|Ethernet TLS| B
 A -->|Wi-Fi TLS| B
 A -->|Approved tether TLS| B
```

Trust boundaries: UI to privileged native core; local machine to untrusted LAN; authenticated peer to filesystem; update service to executable. Treat discovery advertisements, peer metadata, filenames and manifests as untrusted. No virtual network adapter or global routing changes in MVP. Separate platform binding from protocol logic; use explicit interface and endpoint pairs and verify actual traffic. Headless CLI uses the same core without Tauri.

## 29. Low-level design (LLD) — interfaces, sequence and state

Proposed Rust interfaces (names are design contracts, not implemented APIs): `PlatformAdapter::enumerate_paths`, `PlatformAdapter::connect_bound`, `TransferStore::checkpoint`, `ChunkScheduler::lease_next`, `ChunkScheduler::ack_verified`, `Receiver::write_verified_chunk`. Use typed errors, bounded queues, cancellation tokens and backpressure. Avoid holding async locks across network or disk I/O. Keep secrets out of logs and frontend state.

```mermaid
sequenceDiagram
 participant S as Sender
 participant R as Receiver
 S->>R: Discover / connect and authenticate
 S->>R: Offer manifest and capabilities
 R-->>S: User approval, session and missing chunks
 par Path A
 S->>R: Authenticated chunk A
 R-->>S: Durable verified ACK A
 and Path B
 S->>R: Authenticated chunk B
 R-->>S: Durable verified ACK B
 end
 S->>R: Finish request
 R->>R: Verify final hash and publish
 R-->>S: Completion receipt
```

```mermaid
stateDiagram-v2
 [*] --> Offered
 Offered --> Rejected
 Offered --> Accepted
 Accepted --> Transferring
 Transferring --> Paused
 Paused --> Transferring
 Transferring --> Recovering
 Recovering --> Transferring
 Recovering --> Paused
 Transferring --> Verifying
 Verifying --> Completed
 Verifying --> Failed
 Transferring --> Cancelled
 Paused --> Cancelled
 Completed --> [*]
 Rejected --> [*]
 Failed --> [*]
 Cancelled --> [*]
```

Every path must authenticate and bind to the same approved transfer session. Chunk identity includes transfer, file, offset, length and expected hash. Reject invalid ranges and duplicate conflicting writes; idempotently acknowledge already verified durable chunks. Retry expired leases on healthy paths. Persist receipt state only after corresponding data is durable; reconcile on restart. Verify final file before atomic publication where supported; handle cross-volume moves explicitly. Define cancellation retention and cleanup policy in UI. Protocol version and limits must be negotiated and documented before interoperability work.

## 30. Data model and protocol design

```mermaid
erDiagram
 DEVICE ||--o{ TRANSFER : participates
 TRANSFER ||--|{ FILE_ENTRY : contains
 FILE_ENTRY ||--o{ CHUNK_RECEIPT : tracks
 TRANSFER ||--o{ PATH_SAMPLE : measures
 DEVICE {
 string device_id PK
 string public_key
 string display_name
 }
 TRANSFER {
 string transfer_id PK
 string peer_id FK
 string state
 string manifest_hash
 }
 FILE_ENTRY {
 string file_id PK
 string transfer_id FK
 string relative_path
 int size_bytes
 string expected_hash
 }
 CHUNK_RECEIPT {
 string file_id FK
 int chunk_index
 string hash
 string durability_state
 }
 PATH_SAMPLE {
 string transfer_id FK
 string path_id
 int bytes_verified
 int elapsed_ms
 }
```

Use a composite unique key `(file_id, chunk_index)` for receipts; use 64-bit byte counts and validated offsets. Store sender and receiver state locally; the diagram shows logical relationships, not final SQL. Define schema migrations and crash-recovery tests. Store private keys in OS-protected storage where available, not plaintext SQLite. Keep diagnostic samples bounded and deletable. Protocol specification must document framing, authentication, manifest canonicalization, size limits, error codes, timeouts, retry semantics, version compatibility and resume authorization.

## 31. UI/UX design blueprint

Design before implementation using free Penpot or Markdown wireframes. Proposed visual system: neutral slate surfaces, indigo primary, cyan network accent, accessible semantic success/warning/error colors; light and dark themes; 8px spacing rhythm; system font; responsive layout. Never use color alone to communicate state.

```text
+----------------------------------------------------------------+
| NexFuse             Local mode                 Settings         |
+---------------+------------------------------------------------+
| Dashboard     | Send files / folders                           |
| Send          | [ Select files ] [ Select folder ]              |
| Receive       | Nearby devices: [ Laptop B ] [ Manual IP ]      |
| Transfers     | Transfer mode: Turbo / Reliable / Data saver    |
| Networks      | Ethernet   reachable   measured throughput     |
| History       | Wi-Fi      reachable   measured throughput     |
| Diagnostics   | USB tether requires approval if metered         |
| Settings      | [ Review transfer ]                            |
+---------------+------------------------------------------------+
| Active transfer: verified bytes / total | Pause | Cancel        |
+----------------------------------------------------------------+
```

Screen specifications: Dashboard (status and recent activity); Send (manifest preview, peer, path selection, cost consent); Receive (identity, size, destination, conflicts, accept/reject); Transfers (verified progress, per-path speed, ETA, pause/resume/cancel); Networks (adapter, local address, reachability, metered state); History (filter, clear, retry); Diagnostics (firewall and route tests without disabling protections); Settings (identity, storage, privacy, updates, limits). Provide empty, loading, offline, permission-denied, error and recovery states. Mobile uses adaptive navigation and capability-aware controls. Do not display simulated speed as measured speed.

## 32. Risk register and Spiral proof-of-concept gates

| Risk | Impact | Mitigation / evidence |
|---|---|---|
| OS routes both sockets through one interface | High | Bind and verify per-interface counters and packet captures |
| Shared bottleneck eliminates speed gain | High | Compare isolated and simultaneous paths; report negative results |
| Crash corrupts resume state | High | Fault injection around write, flush and checkpoint |
| Peer impersonation or path injection | Critical | Authenticated pairing and session-bound paths; adversarial tests |
| Path traversal, symlinks, disk exhaustion | Critical | Safe destination handling, quotas and hostile manifest tests |
| Mobile data charges | High | Default deny metered/unknown internet paths; explicit limits |
| OS compatibility or signing restrictions | High | Capability fallback and platform-specific release gates |
| Scope creep or paid infrastructure | Medium | Windows MVP first; owner approval for costs and scope changes |

First Spiral cycle: prove baseline single-path CLI, then two independent paths between the two laptops. Record topology, IPs (redact when publishing), adapter counters, file hash, throughput and resource usage. Run repeated comparable trials. If aggregation cannot be demonstrated, investigate routing or hardware before expanding UI or platforms. Do not promise a fixed speed multiplier.

## 33. Verification, validation and traceability

| Test ID | Requirement | Test method |
|---|---|---|
| T-01 | FR-01 | Offline discovery and manual IP on two devices |
| T-02 | FR-02 | Reject unknown identity, invalid session and replay |
| T-03 | FR-03, NFR-01 | Unicode folders, large file, empty file, hash mismatch |
| T-04 | FR-04, NFR-03 | Single-path vs concurrent-path benchmark and adapter counters |
| T-05 | FR-05 | Disconnect each interface during transfer |
| T-06 | FR-06 | Kill process, restart both endpoints, verify durable resume |
| T-07 | FR-07, NFR-04 | Metered/unknown route denied by default; offline operation |
| T-08 | FR-08, FR-09 | Duplicate, changed file, exclusion preview and conflict policy |
| T-09 | FR-10 | Blocked port, unreachable peer, permission denial |
| T-10 | NFR-02 | Measure peak memory and disk usage for large transfers |
| T-11 | NFR-05 | Cross-version and cross-platform capability negotiation |
| T-12 | NFR-06 | Keyboard, contrast and assistive technology checks |

Testing layers: Rust unit/property tests, protocol integration tests, loopback tests, physical two-device system tests, security/fuzz tests, performance regression and user acceptance. Use cargo test, proptest, cargo-fuzz where supported, Wireshark, iPerf3, Playwright or suitable UI tooling. Record build, environment, expected/actual result, evidence, status and defect ID. All tests initially Not Run. Critical security/integrity failures block release; performance claims require reproducible measured evidence.

## 34. DevSecOps, version control and release management

Use Git with short-lived feature branches, protected main where available, small reviewed changes and Conventional Commits. Track architecture decisions in ADRs. CI on free allowances: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, frontend lint/typecheck/tests/build, dependency audit (`cargo audit`/`cargo deny`), secret scanning and license checks. Configure commands for actual workspace features and target OS; CI does not replace physical networking tests. Pin dependencies and CI actions; restrict workflow permissions; never commit signing keys. Generate SBOM and release checksums; use signed updater artifacts and verify installer signing separately. Publish prereleases before stable, use semantic versioning, maintain changelog and documented rollback/recovery; do not roll back to known vulnerable versions. No paid CI or hosting without approval.

## 35. Documentation repository and definition of done

```text
NexFuse.md                           # Master specification (with changelog)
docs/
  01-planning/
    project-charter.md
    feasibility-study.md
    risk-register.md
    product-roadmap.md
    sprint-backlog.md
  02-requirements/
    SRS.md
    functional-requirements.md
    non-functional-requirements.md
    use-cases.md
  03-design/
    HLD.md
    LLD.md
    architecture.md
    database-design.md
    protocol.md
    network-manager.md
    storage-manager.md
    device-discovery-pairing.md
    recursive-transfer.md
    chunk-scheduler.md
    recovery-engine.md
    threat-model.md
    ui-ux.md
    adr/
  04-testing/
    test-plan.md
    test-cases.md
    traceability-matrix.md
    security-testing.md
    benchmark-results.md
  05-release/
    release-checklist.md
    rollback.md
  06-maintenance/
    maintenance-plan.md
  progress.md
```

The master file is authoritative until these separate documents are created and reconciled. Use Mermaid diagrams as editable design source. Definition of ready: requirement ID, acceptance criteria, dependencies, risk and test approach documented. Definition of done: implemented code, tests with actual results, review, updated documentation, no unresolved release-blocking defects, budget compliance and honest status. Keep planned, in-progress, implemented, tested and released statuses distinct.

AI agent execution rule: start by producing charter, SRS, risk register, HLD/LLD, protocol and test plan drafts; request owner review of material decisions. Then execute section 11 phases 0–3 as gated increments. Do not generate the entire product in one pass or start full UI before the multipath proof. Maintain progress and traceability; report blockers, failed experiments and untested claims. This lifecycle is a proposed tailored model, not a guarantee of success or a formal compliance assessment.

## 36. Integrated network connection manager (P0, Windows-first)

The user must be able to discover, select, connect and disconnect networks from NexFuse itself, without routinely opening system network settings. NexFuse is an application-level connection manager using native OS APIs, not an independent Wi-Fi driver or an OS-wide bonding VPN. Mandatory OS permission prompts remain supported. This section extends earlier network discovery requirements and takes precedence over any assumption that all networks must be manually connected before opening NexFuse.

### 36.1 Functional requirements

| ID | Requirement | Acceptance criterion |
|---|---|---|
| NM-01 | Enumerate physical and logical adapters, stable IDs, type, IPs and link status | Detect internal Wi-Fi, USB Wi-Fi, Ethernet and tethered interfaces; refresh on hotplug |
| NM-02 | Scan nearby Wi-Fi per adapter | Display SSID, signal, security, adapter and scan status; handle denied permissions and hidden SSIDs |
| NM-03 | Connect/disconnect from app | Select adapter and SSID, prompt for credentials if needed, await OS result, show actual association and IP readiness; no routine settings navigation |
| NM-04 | Concurrent network assignment | Connect distinct Wi-Fi adapters to different SSIDs without disconnecting unrelated adapters; detect radio limitations |
| NM-05 | Validate paths to authenticated receiver | Probe each selected interface and peer endpoint; distinguish connected from reachable and eligible |
| NM-06 | Aggregate eligible paths | Bind separate sockets to intended interfaces, schedule chunks across paths, verify actual interface counters and end-to-end throughput |
| NM-07 | Cost and privacy controls | Deny metered or unknown-cost paths by default; explicit per-session opt-in, byte counters and configurable cap |
| NM-08 | Restore app-managed connections | Snapshot affected connection state; offer restoration on exit or cancellation; avoid overwriting external user changes; recover after crash where feasible |
| NM-09 | Secure credentials | Prefer OS-managed Wi-Fi profiles; never log passwords or persist plaintext secrets in SQLite, frontend storage or diagnostics |
| NM-10 | Capability-aware fallback | Explain unsupported operations, missing hardware, permissions and unreachable peers; continue on eligible single path |

### 36.2 Hardware and routing constraints

- One conventional Wi-Fi adapter generally associates with one infrastructure network at a time. Two or three independent Wi-Fi networks normally require two or three compatible adapters. Do not promise software-only bypass. Wi-Fi 7 MLO is not equivalent to arbitrary independent SSID bonding.
- Wi-Fi + Ethernet + multiple USB-tethered phones can coexist subject to drivers, OS policy and peer reachability. Ethernet requires a physical link; enabling tethering on a phone may require user action on that phone.
- Both endpoints need reachable addresses on each selected path. Different hotspots, client isolation, overlapping subnets, NAT and firewalls may prevent direct connectivity. Validate routes and authenticated peer identity before scheduling. Remote internet aggregation is separate scope.
- Avoid changing global route metrics, default routes, firewall policy or disabling unrelated adapters. Bind source address and interface as supported, verify actual egress, and reject ambiguous paths. Never silently route LAN transfers through cellular internet.
- Link rate and sum of measured individual speeds are not guaranteed aggregate goodput; shared radio, router, disk and CPU bottlenecks apply.

## 37. Native implementation and platform capability matrix

| Platform | Native approach | Limitations |
|---|---|---|
| Windows (P0) | windows-rs, Native Wi-Fi, IP Helper, Winsock | Location consent and OS policy may restrict scans; adapter and driver dependent |
| Linux (P1) | NetworkManager D-Bus via zbus; socket interface binding | NetworkManager availability, polkit and capabilities; other network managers need adapters |
| macOS (P1) | CoreWLAN via native bridge; interface-bound sockets | Privacy authorization, sandbox and hardware restrictions |
| Android (P2) | ConnectivityManager, WifiNetworkSpecifier, Network.bindSocket | User approval, permissions, concurrent STA support and lifecycle restrictions |
| iOS/iPadOS (P3) | NEHotspotConfiguration, Network framework | No general-purpose nearby Wi-Fi scanner; entitlements, user approval and limited path control |
| Browser | Existing OS connection only | Cannot manage physical adapters or bind arbitrary sockets |

Windows flow: WlanOpenHandle → WlanEnumInterfaces → WlanScan → await scan notification → WlanGetAvailableNetworkList → WlanSetProfile (only if needed and authorized) → WlanConnect → await notification and verify WlanQueryInterface/IP readiness. Use WlanDisconnect only for the selected adapter. Use WlanRegisterNotification for changes and GetAdaptersAddresses for IP inventory. Use IP_UNICAST_IF/IPV6_UNICAST_IF and source binding as appropriate; verify actual egress. Release native handles and allocated buffers. Run blocking native operations outside the async UI thread; do not elevate the entire app by default.

Free dependencies: windows-rs, socket2, Tokio, if-addrs, zbus, Tauri and native platform SDKs. No mandatory paid API. Official references: https://learn.microsoft.com/en-us/windows/win32/api/_nwifi/ ; https://networkmanager.dev/docs/api/latest/ ; https://developer.apple.com/documentation/corewlan ; https://developer.android.com/reference/android/net/ConnectivityManager ; https://developer.apple.com/documentation/networkextension/nehotspotconfiguration . Verify target OS versions and permissions during implementation.

## 38. Network manager design blueprint

```mermaid
flowchart TD
    UI[Network Manager UI] --> M[Connection Manager]
    M --> P[Platform adapter API]
    P --> W1[Internal Wi-Fi]
    P --> W2[USB Wi-Fi]
    P --> E[Ethernet]
    P --> U[USB tethering]
    M --> V[Authenticated peer path validation]
    V --> C[Cost and capability policy]
    C --> S[Multipath chunk scheduler]
    S --> R[Receiving device]
    S --> T[Per-path telemetry]
    T --> UI
```

Extend existing crates rather than duplicate transfer engines: `nexfuse-network` (incorporating the network manager module; no separate `nexfuse-network-manager` crate) owns adapter discovery, Wi-Fi scanning, connection orchestration, credential handling, interface binding, monitoring and platform-facing delegation to `nexfuse-platform`; `nexfuse-turbo` owns path validation scheduling, bandwidth measurement and failover. Shared interfaces in `nexfuse-core` expose capability flags, adapter IDs, connection events and cancellable operations. Tauri commands validate adapter IDs and inputs; secrets never enter telemetry.

```text
+--------------------------------------------------------------+
| NexFuse / Network Manager              Scan again   Settings |
| Connected: 2    Eligible paths: 2      Measured: -- MB/s     |
| Adapter         Network          Status          Action      |
| Internal Wi-Fi  Home Wi-Fi       Peer reachable  Disconnect  |
| USB Wi-Fi       Mobile Hotspot   Available       Connect     |
| Ethernet        Direct LAN       Peer reachable  Disconnect* |
| USB tether      Phone            Metered/unknown Enable...   |
| Mode: [Turbo] [Eco] [Failover] [Manual]                       |
| Per-path speed | Bytes sent | Cost status | Errors           |
| [Restore app-managed connections]        [Start transfer]   |
+--------------------------------------------------------------+
* Logical exclusion from transfer is distinct from disabling a physical link.
```

UI states: unavailable, scanning, available, connecting, awaiting permission, associated, obtaining IP, connected, peer probing, eligible, transferring, degraded, disconnected, failed. Show actionable errors and retry/cancel controls. Display actual measured speed, not invented link totals. Separate OS-connected status from NexFuse-selected status. Do not disconnect an existing network merely because it is excluded from a transfer.

Modes: Turbo schedules across all approved eligible paths; Eco prefers local unmetered paths; Failover uses preferred path and switches on failure; Manual uses only explicitly selected paths. Smart Connect may recommend networks but requires authorization before changing connections or incurring costs.

## 39. SDLC integration, proof of concept and release gates

Add NM-01–NM-10 to SRS, RTM, HLD/LLD, threat model and risk register. Add `docs/03-design/network-manager.md` and record native API/permission decisions in ADRs. Keep Windows-first scope; other platforms remain planned. Implement a CLI native API spike before full Tauri UI. P0 means required for Windows MVP, not that every OS must support the feature at launch.

| Gate | Required evidence |
|---|---|
| NM-G1 | Enumerate adapters and scan Wi-Fi; record permission behavior and actual OS version |
| NM-G2 | Connect and disconnect a selected Wi-Fi adapter from NexFuse; verify OS result, wrong-password handling and no unrelated disconnect |
| NM-G3 | Simultaneously maintain Wi-Fi and Ethernet, then two Wi-Fi adapters if hardware available; prove receiver reachability on each |
| NM-G4 | Transfer one file across independent paths; verify BLAKE3, interface counters and repeatable throughput versus fastest single path |
| NM-G5 | Disconnect/hot-unplug a path mid-transfer; verify failover, durable resume, no corruption and restoration behavior |
| NM-G6 | Test denied permissions, overlapping subnets, isolated hotspots, metered/unknown paths, credential redaction and external network changes |
| NM-G7 | Validate UI controls on physical devices, accessibility, accurate status, no mandatory system-settings navigation for supported operations |

Benchmark target: aim for at least 20% goodput improvement over fastest individual path on suitable independent paths, with identical workload and repeated trials; record failures and shared bottlenecks rather than claiming guaranteed acceleration. No hardware purchase or paid service without approval. All new requirements and tests are initially planned/not run. AI agent must implement real native operations, not simulated connection buttons, and must not claim compatibility or speed gains without evidence.

## 40. Smart Storage & Destination Manager (Windows MVP — P0)

The receiver must select and approve a destination before payload transfer begins. NexFuse displays local drives, removable storage, available bytes, filesystem, writable status and a native folder picker. No routine manual system configuration is required. Sender receives only acceptance, rejection and necessary capacity/status information; never expose the receiver's full filesystem remotely.

| ID | Priority | Requirement |
|---|---|---|
| ST-01 | P0 | Enumerate receiver volumes and display capacity, free space, filesystem and removable/read-only status where available. |
| ST-02 | P0 | Select an existing folder or explicitly create a new folder; preserve relative directory structure. |
| ST-03 | P0 | Validate manifest sizes using checked integer arithmetic; estimate additional allocation, staging, metadata and safety headroom; block insufficient space. |
| ST-04 | P0 | Check actual destination write permissions, filesystem file-size limits (including FAT32), invalid names, case collisions and path limits before acceptance. |
| ST-05 | P0 | Offer skip verified identical, rename, or explicitly approved replace; never silently overwrite or delete existing files. |
| ST-06 | P0 | Monitor capacity and write failures throughout transfer; pause safely on disk-full, removal or permission failure. |
| ST-07 | P0 | Persist completed chunk receipts and resume after revalidation of destination identity, manifest and staged data. |
| ST-08 | P0 | Verify integrity before finalizing files; keep incomplete data clearly marked and avoid unnecessary full-file copies. |
| ST-09 | P1 | Recommend eligible drives based on free capacity, filesystem compatibility and measured performance; receiver approves. |
| ST-10 | P1 | Optional allocation/reservation where supported; report failure and account for concurrent transfers. |
| ST-11 | P1 | Detect verified duplicates to avoid retransmission; do not assume matching name or size implies identical content. |
| ST-12 | P2 | Optional multi-drive placement of whole files with explicit mapping and approval; game library detection and disk benchmarking. |

### 40.1 Capacity and recovery policy

Use bytes internally and label decimal GB versus binary GiB accurately. Required additional bytes depend on missing chunks, actual allocation, staging strategy, replacement policy and filesystem overhead. Do not count existing verified staged bytes twice. A free-space check is not a guarantee: quotas, concurrent writers, sparse allocation, compression and removable media can change availability. Maintain a configurable safety margin and track in-flight allocations per volume. Do not advertise guaranteed reservation on unsupported filesystems.

Example: a new 100 GB transfer to C: with 45 GB free must be blocked; D: with 210 GB free may be eligible after overhead and permissions checks. The receiver may choose E: external storage instead. If capacity falls mid-transfer, stop scheduling new chunks, safely persist only durable verified receipts, report required additional capacity and allow retry. Changing destination requires explicit approval and revalidation or a controlled migration of staged data; never silently discard progress. Cancellation offers keep partial data or explicitly remove only app-owned staging files.

## 41. Storage architecture, implementation and security

```mermaid
flowchart TD
 A[Sender manifest] --> B[Receiver destination picker]
 B --> C[Storage and path preflight]
 C --> D{Eligible and approved?}
 D -->|No| B
 D -->|Yes| E[Transfer scheduler]
 E --> F[Staged writes and durable receipts]
 F --> G{Storage or write failure?}
 G -->|Yes| H[Pause and revalidate]
 H --> C
 G -->|No| I[Verify integrity and finalize]
```

Proposed module: `crates/nexfuse-storage/` with `volumes.rs`, `destination.rs`, `capacity.rs`, `path_policy.rs`, `conflicts.rs`, `staging.rs`, `monitor.rs`, `recovery.rs` and platform adapters. Expose typed preflight results and actionable errors to the Tauri UI. Integrate with transfer scheduler and SQLite session state; persist destination identity, relative paths, conflict decisions, staging locations and durable chunk receipts. Do not store credentials or unnecessary absolute paths in shared telemetry.

| Technology | Role |
|---|---|
| sysinfo | Volume discovery and capacity metadata |
| fs2 | Filesystem space queries where supported |
| std::fs / walkdir | Local filesystem operations and traversal |
| blake3 / rusqlite | Integrity and durable session metadata |
| Tauri Dialog Plugin | Native destination folder picker |
| Windows GetDiskFreeSpaceExW | Caller-available capacity including quota effects |

All proposed dependencies are free to use subject to license review; no paid service required. Validate crate versions and platform support before implementation. Use platform-aware safe path resolution; reject absolute paths, traversal, reserved names, unsafe symlinks/junctions/reparse points and destination escapes, including races between validation and writing. Use safe staging and atomic finalization where supported; do not promise atomic cross-volume moves. Preserve existing destination files until verified replacement is explicitly approved and safe. Treat disk-full and permission errors as recoverable where possible; never mark unflushed data durable.

## 42. Receiver UI and SDLC verification gates

```text
Receive files — Game Backup (100 GB, 1,248 files)
C: System SSD      45 GB free   Insufficient
D: Internal SSD   210 GB free   Eligible / recommended (P1)
E: External HDD   680 GB free   Eligible if writable
Destination: D:\\NexFuse\\Game Backup  [Browse] [New folder]
Required additional space: calculated from manifest and staging
Conflicts: [Review]  Remaining capacity: estimated
[Reject] [Accept transfer — enabled only after preflight]
```

Show distinct states: checking, awaiting receiver approval, ready, insufficient space, permission denied, unsupported filesystem, conflict, transferring, paused for storage, verifying and complete. Display required and available capacity, actionable errors and progress. Never present a simulated storage value as a real measurement. Recommendations are P1; manual drive/folder selection and validation are P0.

| Gate | Required evidence |
|---|---|
| ST-G1 | Enumerate real internal and removable drives; compare available bytes with OS; select/create folder. |
| ST-G2 | Reject insufficient capacity, quota exhaustion, read-only folder, invalid paths and oversized FAT32 files. |
| ST-G3 | Test duplicate, rename, skip and approved replace without unintended data loss. |
| ST-G4 | Force disk-full and concurrent allocation during transfer; verify safe pause, accurate error and successful resume. |
| ST-G5 | Unplug/reconnect external storage; verify volume identity, staged chunk integrity and restart recovery. |
| ST-G6 | Test traversal, symlink/junction escapes, case collisions, malicious manifests and overflow. |
| ST-G7 | Verify final hashes, no unnecessary full-size copy, correct folder structure and accessible receiver UI. |

Add ST-01–ST-12 to SRS, RTM, HLD/LLD, threat model and risk register; add `docs/03-design/storage-manager.md`. Implement and test P0 preflight and recovery before Windows MVP release; P1/P2 remain deferred unless explicitly approved. All requirements are planned and tests not run. No automatic deletion, silent destination switching, or unsupported compatibility claims.

## 43. Smart Device Discovery & Secure Pairing

**Status:** Proposed, unimplemented. Windows-first P0; no account, manual IP entry or cloud dependency for ordinary local discovery. Both endpoints run NexFuse. One authenticated device identity represents all verified interfaces of a peer, not one device per IP address.

| ID | Priority | Requirement |
|---|---|---|
| DP-01 | P0 | Discover peers on each approved local interface using mDNS/DNS-SD, with bounded UDP discovery fallback. |
| DP-02 | P0 | Generate persistent cryptographic device identity; store private keys using OS-protected storage. Friendly names and UUIDs are metadata, not authentication. |
| DP-03 | P0 | Pair using an authenticated key exchange with transcript-bound short authentication string displayed on both devices; require explicit confirmation on both sides. |
| DP-04 | P0 | Support manual IP/port connection when discovery fails, with the same authentication and consent checks. |
| DP-05 | P0 | Merge interface candidates only after cryptographic proof of the same peer identity; validate each path before scheduling chunks. |
| DP-06 | P0 | Require receiver approval of manifest, destination and storage preflight before sending file payloads. |
| DP-07 | P0 | Manage trusted devices, rename, revoke, block and re-pair after key changes; trust does not imply automatic file acceptance. |
| DP-08 | P0 | Provide Everyone nearby, Trusted devices and Invisible visibility modes; default to restricted discovery on approved private networks. |
| DP-09 | P0 | Expire pairing sessions, limit attempts, reject replay and duplicate sessions, and provide actionable firewall/isolation diagnostics. |
| DP-10 | P1 | QR pairing containing ephemeral invitation and authenticated key fingerprint, not reusable credentials. |
| DP-11 | P1 | In-app hotspot creation/join on supported hardware with explicit consent and restoration. |
| DP-12 | P2 | Remote connection ID, authenticated rendezvous, ICE/STUN/TURN or equivalent NAT traversal and optional relay. |
| DP-13 | P3 | Multi-device group transfers with independent authorization, storage checks and progress per recipient. |

### Connection scenarios

- Shared Wi-Fi, direct Ethernet and shared hotspot: local operation without internet if peer traffic is permitted.
- Multiple shared networks: use only independently reachable, authenticated paths; no guarantee of additive throughput.
- Separate homes/cities: future remote mode; discovery broadcasts do not traverse the internet. Relay/rendezvous may incur infrastructure and cellular costs; require explicit owner and user approval.
- No router: supported hotspot or direct cable; address configuration may require OS permissions. Do not disable firewalls or silently change global routes.
- Mobile and macOS/Linux support follows existing platform roadmap; Android/iOS discovery, local-network permission and background restrictions require physical testing.

## 44. Discovery, pairing and multipath architecture

```mermaid
sequenceDiagram
    participant S as Sender
    participant R as Receiver
    S->>R: Discover / manual endpoint (untrusted)
    S->>R: Authenticated key exchange
    R-->>S: Key exchange response
    Note over S,R: Both display and confirm transcript-bound code
    S->>R: Confirm pairing and pin peer identity
    R-->>S: Authenticated candidate endpoints
    S->>R: Interface-bound path challenges
    R-->>S: Authenticated path responses
    S->>R: Transfer manifest
    Note over R: Select destination, validate capacity and permissions
    R-->>S: Explicit transfer acceptance
    S->>R: Encrypted chunks across validated paths
    R-->>S: Durable chunk acknowledgments
```

Discovery advertisements are untrusted hints; minimize advertised metadata and never broadcast credentials or file lists. Enumerate per-interface IPv4/IPv6 candidates, retain interface scope for link-local addresses, deduplicate advertisements, expire stale candidates and monitor address changes. Bind sockets to the intended interface and verify actual egress. Each additional path must authenticate to the pinned peer and bind to the same transfer session with fresh nonces and replay protection. Reject mismatched identities and stale session tokens. Use reviewed cryptographic protocols/libraries; a six-digit code is a verification aid, not an encryption key. If using an entered low-entropy secret rather than a comparison code, require a reviewed PAKE design. Never invent custom cryptography.

Suggested modules (consolidated into the §7 workspace): `nexfuse-transfer/src/discovery/` (interface scanner, mDNS, UDP fallback, candidate cache), `nexfuse-transfer/src/pairing/` (identity, handshake, trust store, invitation lifecycle), `nexfuse-network` (interface binding, connection manager, path validation), and `nexfuse-storage` / `nexfuse-turbo` (manifest, consent, preflight, durable resume). Candidate states: discovered, pairing, trusted, validating path, ready, unavailable, blocked. Trust revocation terminates active authorized sessions and invalidates future reconnect tokens. Resume must reauthenticate the same peer and transfer manifest.

| Technology | Proposed role |
|---|---|
| mdns-sd | Local service discovery |
| Tokio / socket2 | Bounded UDP discovery, concurrent interface-bound connections |
| uuid | Non-security device/session metadata |
| rustls / quinn | Reviewed encrypted transport; validate identity pinning and per-path session binding |
| ed25519-dalek | Device signatures if required by reviewed protocol design |
| rusqlite | Trust metadata and durable state; private keys stored separately in OS-protected storage |
| qrcode | P1 ephemeral pairing invitations |
| ICE / STUN / TURN | P2 remote connectivity; operational costs assessed separately |

Validate dependency maintenance, licenses, platform permissions and protocol choices through ADRs. No mandatory paid services for LAN pairing.

## 45. Device discovery UI, security and SDLC verification gates

```text
Nearby devices                         [Scan] [Visibility]
ROG Laptop       Windows 11   2 candidate paths   [Connect]
POCO X4 Pro      Android      1 candidate path    [Connect]
[Manual IP] [Trusted devices] [QR pairing — P1]
Pairing: ROG Laptop
Compare code on both devices: 482 619 (illustrative)
[Reject] [Codes match]
Verified paths: Wi-Fi / Ethernet (actual measurements only)
[Select files] -> Receiver destination and consent -> Transfer
```

Distinguish discovered, paired, reachable and active paths; never present candidate counts as verified paths. Show permission requests, firewall guidance, hotspot isolation and hardware limitations. Offer accessible keyboard navigation, pairing timeout and cancellation. Invisible mode stops unsolicited discovery responses; trusted-only mode must not disclose identity to arbitrary unauthenticated probes. Do not claim anonymity on a local network. No remote discovery or telemetry by default.

| Gate | Required evidence |
|---|---|
| DP-G1 | Discover two physical Windows devices across approved Wi-Fi/Ethernet interfaces; deduplicate peer identities and expire stale entries. |
| DP-G2 | Pair with matching code and mutual confirmation; reject mismatch, timeout, replay, spoofed names, MITM attempts and excessive requests. |
| DP-G3 | Verify manual IP fallback, firewall denial, multicast blocked, hotspot client isolation and IPv6 scope handling. |
| DP-G4 | Pair once, authenticate additional paths, prove interface-specific traffic and reject an endpoint belonging to a different device. |
| DP-G5 | Verify trusted-device persistence, key rotation/re-pairing, revocation, blocking and visibility controls across restart. |
| DP-G6 | Reject unsolicited payloads; enforce receiver manifest approval and ST-01–ST-12 storage checks before transfer. |
| DP-G7 | Disconnect/reconnect a path and restart an endpoint; reauthenticate peer, resume verified chunks and check final hashes. |
| DP-G8 | Test malformed advertisements, discovery floods, oversized metadata, secret-free logs and accessible UI. |

Integrate DP-01–DP-13 into SRS, RTM, threat model, HLD/LLD, risk register and backlog; create `docs/03-design/device-discovery-pairing.md`. P0 discovery and secure pairing are mandatory Windows MVP gates. Validate the protocol and multi-interface identity proof during the risk-first Spiral prototype, before full UI development. P1/P2/P3 remain deferred unless approved. All gates are planned, not passed; no implementation or measured results are claimed.

---

## 46. Sender and receiver network negotiation (P0)

**Decision:** Smart Auto is the default; both endpoints retain authority over their own adapters. The sender initiates a transfer and may request Turbo; the receiver approves incoming data, destination and any additional local network changes. Manual, Eco and Failover modes remain available. Neither endpoint can remotely change the other's network settings or authorize cellular usage on its behalf.

- Enumerate local interfaces, addresses, link status, metering and capabilities; exchange candidate endpoints only after secure pairing. Match by authenticated reachability, not SSID or adapter name.
- Establish a control channel, then mutually authenticate each additional data channel against the paired identity and transfer session. Bind sockets to intended local addresses/interfaces; verify route and interface counters on both ends.
- Offer guided direct Ethernet addressing when needed, with explicit elevation, collision checks, no unnecessary default gateway, and rollback of only app-owned changes. Never disable firewalls or silently disconnect Wi-Fi.
- Measure path goodput, RTT, loss and shared bottlenecks; select only approved paths. One working path is sufficient. Reauthenticate new paths; requeue expired leases on failure. If all paths fail, pause durably.
- Example (illustrative): Wi-Fi 192.168.1.20 -> 192.168.1.36; direct Ethernet 192.168.10.1 -> 192.168.10.2. At 30 and 100 MB/s, ideal aggregate is 130 MB/s, not a promised result. Disk, CPU and shared network limits apply.

```mermaid
sequenceDiagram
 participant S as Sender
 participant R as Receiver
 S->>R: Pair and request transfer
 R->>S: Approved candidate endpoints
 S->>R: Authenticated Wi-Fi path probe
 S->>R: Authenticated Ethernet path probe
 R->>S: Path validation results
 S->>R: Manifest and transfer offer
 R->>S: Destination and acceptance
 par Wi-Fi
 S->>R: Chunk stream A
 and Ethernet
 S->>R: Chunk stream B
 end
 R->>S: Durable acknowledgements
```

## 47. Recursive File System & Directory Transfer Engine (P0)

Accept multiple selected roots, files and folders; preserve relative hierarchy, empty directories, zero-byte files and duplicate basenames in different directories. The receiver selects a destination root independent of sender absolute paths. Assign distinct root IDs and resolve overlapping selections and root-name collisions before transfer. No ZIP staging required.

Use iterative or bounded recursive traversal (`walkdir` initially), bounded file handles and disk-backed indexes. Include hidden files according to explicit policy; never silently omit inaccessible entries. Skip symlinks, junctions and other reparse points by default, report them, and avoid loops. Hard links copy as ordinary contents initially. Preserve timestamps where supported (P1); ACLs, sparse files and link preservation are separately negotiated future capabilities. Do not promise unlimited nesting: respect platform path limits and explicit resource quotas.

Example: `E:\Games\Game\Assets\Textures\HD\texture.pak` maps to `D:\Received\Game\Assets\Textures\HD\texture.pak`. Files in different directories can be transferred concurrently. Finalize directory metadata after children are complete. Source changes, locked files and scan errors must produce explicit retry/skip/failure outcomes; skipped entries mean partial completion, not full success.

## 48. Streaming Manifest Architecture (P0)

Separate control plane (pairing, manifest, destination consent, capabilities, acknowledgements) from data plane (authenticated chunk streams). Scan incrementally into SQLite; send bounded manifest pages, not an unbounded JSON object. Complete and validate the approved manifest before payload transfer in MVP; later pipeline approved subsets only with explicit consent semantics.

```json
{"version":1,"transfer_id":"example","root_id":1,"page":0,"entries":[{"id":1,"type":"directory","path":"Assets/Textures/HD"},{"id":2,"type":"file","path":"Assets/Textures/HD/texture.pak","size":10737418240,"chunk_size":4194304,"chunk_count":2560},{"id":3,"type":"directory","path":"Screenshots"}]}
```

Production schema includes root mapping, stable entry ID, normalized relative path components, type, length, source version/fingerprint, negotiated chunk layout, optional metadata and authenticated integrity information. Bind manifest version/digest to consent and resume. Reject duplicate IDs, conflicting paths, invalid sizes, integer overflow, missing parents (or synthesize explicitly validated parents), oversized pages and unsupported types. Validate cumulative counts and bytes; use explicit end marker and digest. Hash chunks on demand rather than requiring a full extra disk pass; final file integrity must be checked against authenticated sender expectations. Detect source changes before/during reads; no claim of snapshot consistency without snapshot support.

Suggested tables: `roots`, `manifest_entries`, `manifest_pages`, `chunk_receipts`, `path_metrics`, `transfer_errors`. Index by transfer/root/entry and status; paginate UI and scheduler queries. Use schema migrations and bounded transactions.

## 49. Adaptive Chunking & Small File Batching (P0)

Use fixed logical chunk boundaries per file/manifest; default 4 MiB, shorter final chunk, zero chunks for empty files. Chunk ID, file ID, offset, length and BLAKE3 hash identify data. Offset = chunk index × negotiated size, with checked arithmetic. Receiver accepts out-of-order chunks only within validated file bounds. No per-chunk temporary files. Single-network mode uses the same engine with one path worker.

Small files (initial threshold 64 KiB) may be packed into bounded protocol frames (initial payload limit 1 MiB), each record carrying entry ID, length, hash and payload. Receiver validates each record and writes separately; acknowledge durable entries individually so retry does not require replaying successful files. Bound record count and encoded/decoded sizes. Optional Zstandard only when beneficial, with decompression limits; skip already compressed content by default. Never require archive creation or extraction.

Negotiate chunk size before transfer; never alter boundaries mid-session. Adapt in-flight windows rather than chunk geometry in MVP. Later test 1/4/8/16 MiB options. A decimal 100 GB file at 4 MiB requires 23,842 chunks. All tuning values are hypotheses.

## 50. Intelligent Transfer Scheduling Algorithms

Start with FIFO as a measurable baseline, then implement byte-based Deficit Round Robin (DRR) across small, medium and large queues; faster available path workers pull more eligible work. Separate file fairness from path selection. Use positive byte quanta, bounded deficits, aging, and a capped retry budget; do not starve bulk data or small files. Batch small entries, pipeline large chunks, and prefer contiguous read/write windows where disk efficiency requires it.

```text
while transfer active:
  replenish queue deficits by configured byte quantum
  for each ready authenticated path with available credits:
    choose eligible retry or fair queue item fitting deficit and buffer budget
    acquire bounded lease and dispatch to path
  on durable ACK: mark complete, release credits, update goodput
  on timeout/path failure: expire lease and requeue unacknowledged item
```

Use unique lease generations and idempotent receipts to handle late or duplicate arrivals. Bound retries and apply backoff; terminal errors are visible. Estimate goodput using smoothed measurements; adapt path credits to bandwidth-delay product and receiver backpressure. Avoid duplicate speculative sends in MVP. Smart Auto is default; optional small-first, large-first, sequential, custom priority and disk-optimized modes follow benchmarking (P1). FIFO and fair adaptive scheduling are P0 validation targets.

## 51. Memory, CPU and Disk Resource Management

| Setting | Initial engineering default |
|---|---|
| Logical chunk | 4 MiB |
| Small file threshold | 64 KiB |
| Batch payload | 1 MiB |
| Initial in-flight chunks per path | 4, subject to global credits |
| Global payload buffer budget | 64 MiB per process, configurable |
| Manifest page | 1,000 entries plus encoded byte cap |
| Transport | TCP + TLS; QUIC evaluated later |
| Persistence | SQLite |

Use bounded Tokio channels, semaphores, reusable byte buffers, bounded blocking filesystem/hash workers, limited open files and receiver-issued credits. Account for read, send, receive, decompression and write buffers within the budget; total RSS also includes UI, database and runtime overhead. Avoid one task per file or chunk. Use disk-backed manifest/receipt indexes and bounded reordering. Throttle on slow HDD, SSD saturation, CPU pressure, low memory or battery policy. Do not promise aggregate throughput above disk or CPU capacity. Expose diagnostics without leaking paths or secrets by default.

Architecture: modular monolith with hexagonal ports for filesystem, network, persistence and clock; producer-consumer pipeline; actor-style path workers; explicit transfer state machine; event-driven UI. Begin with a few crates/modules and split only when justified. No mandatory Redis, Kafka, Kubernetes or cloud backend.

```mermaid
flowchart TD
 A[Recursive scanner] --> B[Disk-backed manifest]
 B --> C[Approved file queues]
 C --> D[Fair scheduler and credits]
 D --> E[Wi-Fi worker]
 D --> F[Ethernet worker]
 E --> G[Authenticated receiver]
 F --> G
 G --> H[Safe offset writes]
 H --> I[Durable receipts and verification]
 I --> J[Publish verified files]
 I --> D
```

## 52. Durable Transfer Recovery Architecture (P0)

State machine: Scanning -> ManifestReady -> AwaitingApproval -> Transferring -> Verifying -> Completed. Transferring may enter Paused/Recovering and return only after peer, manifest, destination and source validation. Failed, Cancelled and Partial are explicit outcomes. Persist state and destination mapping; do not silently relocate partial files.

Write verified chunks into app-owned partial files on destination filesystem using checked offsets. Batch flush data to durable storage before committing durable receipt records; only then send durable ACK. A crash between flush and database commit may cause safe retransmission. Database durability settings must be verified; SQLite alone does not guarantee file durability. On restart reconcile receipts and partial files, rehash uncertain data, and invalidate changed sources. Duplicate chunks must be idempotent; reject conflicting payloads. Verify final file length and hash, then publish with safe same-filesystem rename and explicit conflict policy. Track publication state and reconcile crashes around rename; flush directory metadata where supported. Do not claim universal power-loss guarantees across all filesystems/hardware.

Handle path loss, disk full, external drive removal, application termination and receiver restart without discarding confirmed progress. Cancel offers keep/delete app-owned partials; never delete unrelated files. Retain recovery metadata according to user policy.

## 53. Filesystem Security and Edge Cases (P0)

Treat manifests and filenames as untrusted. Validate relative components before writes: reject absolute paths, drive/UNC/device paths, traversal, NUL, alternate data streams and reserved Windows names; detect case/Unicode normalization collisions, trailing dot/space issues and path length limits. Never silently rename. Use capability-oriented or handle-relative filesystem operations with no-follow/reparse-point protections; lexical prefix checks alone are insufficient. Validate against symlink/junction swaps and TOCTOU races on Windows; use platform-specific safe operations and fail closed when unavailable.

| Edge case | Required outcome |
|---|---|
| Empty directory / zero-byte file | Explicit creation |
| Deep nesting / huge manifest | Bounded traversal, quotas and clear errors |
| Symlink / junction / loop | Skip and report by default |
| Same basename in different directories | Preserve relative paths |
| Destination conflict | Explicit skip/replace/rename policy |
| Locked or changing source | Retry or report; invalidate affected state |
| FAT32 file limit / insufficient space | Preflight and safe pause |
| Malformed chunk / decompression bomb | Reject with bounded resource use |
| Destination replaced during transfer | Stop safely, revalidate handles |
| Permission/metadata incompatibility | Report; never elevate silently |

Use `walkdir`, `tokio`, `bytes`, `socket2`, `rustls`, `blake3`, `rusqlite`, `serde`/`prost`, optional `zstd`, `filetime`, `cap-std` where appropriate, and Windows-specific filesystem APIs. Library choice does not itself prove security. Fuzz protocol decoders and path validators; test real Windows reparse points and races.

## 54. Benchmarking and SDLC Verification

All gates are planned, not passed. Use the Hybrid Agile–Spiral risk-first process and update SRS, RTM, HLD/LLD, threat model, backlog and risk register. Compare identical datasets and hardware against FIFO, single-path NexFuse and suitable tools (Robocopy/LocalSend/Rsync where applicable). Record versions, disk type, topology, interface counters, elapsed time including scan/verification, payload goodput, CPU, peak RSS, open handles, recovery time and hashes. Repeat runs; report median and variability, not cherry-picked maxima.

| Gate | Acceptance evidence |
|---|---|
| FS-G1 | Nested tree (50 levels within OS limits), empty dirs and zero-byte files match manifest exactly |
| FS-G2 | 100 GB single file; correct out-of-order chunk writes and final hash |
| FS-G3 | 100,000 small files and 10,000 mixed files; compare batching/DRR with FIFO |
| FS-G4 | One million entries stretch target; bounded queues and paged UI, no unbounded memory growth |
| FS-G5 | Wi-Fi only, Ethernet only and combined; verify actual interface traffic; evaluate prior 20% improvement target on independent paths |
| FS-G6 | Unplug/reconnect each path; no lost acknowledged progress; all-path loss pauses |
| FS-G7 | Force process termination around write/flush/receipt/rename; reconcile and verify hashes |
| FS-G8 | Disk full, external drive removal, locked and changing files; explicit recoverable outcomes |
| FS-G9 | Traversal, reparse races, malformed manifests, overflow, oversized frames and collisions rejected |
| FS-G10 | Both endpoints consent to network changes; metered denial and rollback tested |
| FS-G11 | Slow receiver backpressure; bounded buffers, fairness and no deadlocks |
| FS-G12 | Duplicate/late/corrupted chunks; idempotent recovery and correct final output |

Release gates: correctness and security before performance claims; P0 failures block release. One million entries and 20% gain are evaluation targets, not guaranteed capabilities. Document failures and tradeoffs. Use `criterion`, `proptest`, `cargo-fuzz`, `tracing` and physical Windows devices. Add tests to CI where reproducible; physical network and crash tests require dedicated runs.

## 55. Architecture Decision Records and Research References

| ADR | Decision | Rationale / alternative |
|---|---|---|
| ADR-046 | Bilateral network consent + authenticated reachability | Avoid unilateral adapter changes and SSID-only matching |
| ADR-047 | Manifest-driven hierarchy | Independent transfer order; avoid folder-by-folder copying or ZIP staging |
| ADR-048 | Disk-backed paged manifest | Bounded memory versus giant in-memory JSON |
| ADR-049 | Fixed chunks + bounded small-file batches | Stable resume versus changing boundaries mid-transfer |
| ADR-050 | FIFO baseline then DRR + path credits | Measure benefit versus strict smallest/largest-first |
| ADR-051 | Modular monolith + hexagonal ports | Avoid premature microservices and excessive crates |
| ADR-052 | Durable receipt after data flush | Avoid false progress after crash |
| ADR-053 | Safe handle-relative destination writes | Prevent traversal and reparse escapes |
| ADR-054 | TCP/TLS first, application-level multipath | Windows-first portability; evaluate QUIC later |

Reference designs (architectural inspiration, not copied code or comparative benchmark results):

- Syncthing Block Exchange Protocol: https://docs.syncthing.net/specs/bep-v1.html — relative paths, indexes, block metadata and exchange.
- Rsync architecture: https://rsync.samba.org/how-rsync-works.html — generator/sender/receiver pipeline.
- Rsync manual: https://rsync.samba.org/ftp/rsync/rsync.1 — incremental recursion and file handling.
- Rclone documentation: https://rclone.org/docs/ — concurrent transfers and checks.
- IETF RFC 8684: https://www.rfc-editor.org/rfc/rfc8684.html — multipath TCP principles; NexFuse does not require OS MPTCP.
- WalkDir: https://github.com/BurntSushi/walkdir — recursive Rust traversal.

Suggested code modules: `filesystem/{scanner,path_validator,metadata}`, `manifest/{builder,index,pagination}`, `chunking/{chunker,batcher,verifier}`, `scheduler/{queues,fairness,path_metrics,backpressure}`, `transfer/{sender,receiver,worker,recovery}`. Keep network, security, storage and persistence behind interfaces. Create `docs/03-design/recursive-transfer.md`, `docs/03-design/scheduler.md` and corresponding ADRs/test evidence. No mandatory paid infrastructure for LAN MVP. All proposed defaults and decisions remain subject to prototype results and owner approval; no implementation, benchmark or security audit is claimed.

---

## 56. Dynamic Work Stealing and Path-Aware Chunk Scheduling

**Status:** Proposed design; not implemented or benchmarked. Extends sections 49–52 and 54. All local scheduling works offline; no internet, cloud coordination or cellular data is required.

### 56.1 Requirements

| ID | Requirement | Priority |
|---|---|---|
| WS-01 | Maintain a shared logical queue of unfinished chunks; no permanent path ownership. | P0 |
| WS-02 | Each authenticated path worker pulls eligible work when its bounded in-flight window has capacity. | P0 |
| WS-03 | Estimate per-path goodput, RTT, queue delay and failure rate; adjust dispatch and window sizes. | P0 |
| WS-04 | Reclaim expired or disconnected attempts and safely retry on another path. | P0 |
| WS-05 | Deduplicate verified chunks and commit each logical chunk only once. | P0 |
| WS-06 | Detect tail stragglers and compare waiting with restarting on a faster path. | P1 |
| WS-07 | Support bounded speculative duplicate attempts and cancel losing attempts. | P1 |
| WS-08 | Respect receiver storage backpressure, user network consent, memory budgets and fairness. | P0 |

### 56.2 Example: unequal network speeds

Illustrative 12 MB file, twelve 1 MB chunks, Ethernet 8 MB/s and hotspot 1 MB/s. These are hypothetical usable local rates, not link advertisements or measured NexFuse performance.

| Strategy | Ethernet chunks | Hotspot chunks | Ideal completion |
|---|---:|---:|---:|
| Fixed allocation | 8 | 4 | 4.00 s |
| Ethernet only | 12 | 0 | 1.50 s |
| Naive pull scheduling (second hotspot chunk starts at 1 s) | 10 | 2 | 2.00 s |
| Tail-aware allocation | 11 | 1 | 1.375 s |

A continuous divisible-data lower bound is 12/9 = 1.333 s, but indivisible 1 MB chunks make 1.375 s the optimal completion in this example. At t=1 s, Ethernet has finished eight chunks and hotspot one. Assign the remaining three chunks to Ethernet instead of starting another slow hotspot chunk. Dynamic pull alone does not guarantee optimal completion; tail awareness matters.

```mermaid
flowchart TD
    Q[Shared pending chunk queue] --> S[Path-aware scheduler]
    S --> E[Fast Ethernet worker]
    S --> H[Slow hotspot worker]
    E --> R[Receiver verification and durable commit]
    H --> R
    R --> A[Durable acknowledgement]
    A --> S
    E -->|Failure or expired lease| Q
    H -->|Failure or expired lease| Q
    S --> T[Tail straggler evaluator]
    T -->|Bounded retry or hedge| E
```

### 56.3 Scheduler design

- Single scheduler actor owns logical chunk state; path workers own transport attempts only. Use bounded Tokio channels and receiver-advertised credits.
- Keep manifest-defined chunk IDs, offsets, lengths and hashes immutable. Do not split or change chunk boundaries mid-transfer unless a separately versioned subchunk protocol is introduced.
- Select eligible chunks using existing file fairness policy (section 50), then choose paths using predicted completion time. Fast workers naturally consume more work. Prefer a central pull queue over per-path queues; if local prefetch queues exist, steal only unstarted tasks atomically.
- Estimate goodput with smoothed verified payload rates; separately track RTT, progress, loss, queue depth and shared bottlenecks. Do not infer usable throughput from adapter link speed alone.
- Near completion, compare candidate assignments with the projected transfer makespan; leave a slow path idle when assigning another chunk would delay completion. Use hysteresis and bounded probing to avoid oscillation or permanently starving recovering paths.
- On path failure, revoke the attempt lease and return unfinished work to the queue. Retry with bounded backoff; pause if no authorized reachable path remains. A late valid acknowledgement must be reconciled idempotently.
- Apply the global buffer budget and receiver credits across all attempts, including duplicates. Do not allocate an entire file in RAM.

## 57. Straggler Detection and Speculative Transfer Engine

### 57.1 Decision model (P1)

For a chunk of size C, verified/observed progress fraction p, slow-path goodput Vs and alternative goodput Vf:

```text
wait_eta  = (C * (1 - p)) / Vs + remaining_protocol_delay
retry_eta = alternative_queue_delay + C / Vf + setup_and_commit_delay
```

Progress is an estimate, not a durable acknowledgement. Restart the whole chunk unless independently verified resumable subranges are supported. Compare total transfer makespan, not merely the individual chunk ETA; a faster worker may have more useful pending work.

Example: 4 MB chunk, 35% progress, hotspot 1 MB/s, idle Ethernet 8 MB/s. Waiting takes approximately 2.60 s; restarting takes 0.50 s; potential saving 2.10 s before overhead. If hotspot is nearly finished or Ethernet is busy, waiting may be better.

### 57.2 Safe attempt lifecycle

```text
Logical chunk: Pending -> Active -> Verified/Durable -> Complete
Attempt: Issued -> Sending -> AwaitingAck -> Committed
                                  |-> Failed / Expired / Cancelled
```

- Identify attempts by transfer ID, chunk ID, attempt ID and lease generation. Authenticate each path and validate manifest membership, length, offset and hash.
- For pending chunks, dispatch directly to an available worker. For active stragglers, either cancel and retry, or hedge by issuing a second attempt while the original continues.
- Receive competing attempts into isolated bounded buffers or staging areas; never allow simultaneous writes to the same final range. A per-chunk commit arbiter accepts the first valid durable result, then acknowledges and cancels losing attempts. Duplicate or late packets cannot overwrite committed data.
- A durable acknowledgement follows the persistence and recovery rules in section 52. Crash recovery reconciles staged data and journal state; an acknowledgement lost in transit must not create duplicate logical commits.
- Proposed initial hedge policy: tail-only or stalled attempts, at most one duplicate per logical chunk, at most two concurrent hedges per transfer, and a 5% extra payload budget (allow one chunk for small transfers). Require predicted savings exceeding both 100 ms and 20% of wait ETA. These are tunable experimental defaults, not validated thresholds.
- Disable hedging on metered paths unless explicitly authorized; never enable mobile data or connect to new networks silently. Stop hedging under receiver disk pressure, memory pressure or shared-path congestion.
- P0 ships reliable pull scheduling, tail-aware dispatch, timeout/retry and idempotency; P1 adds speculative concurrent attempts only after correctness gates pass.

### 57.3 UI and diagnostics

Display per-path measured speed, active chunks, completed unique bytes, retry count, duplicate bytes and path state (active, idle, degraded, disconnected). Overall progress counts unique durable bytes only. Explain idle slow paths as 'Optimizing completion time'; show reassignment and failover in diagnostics without exposing sensitive network credentials. All metrics remain local by default.

## 58. SDLC verification gates for dynamic scheduling

| Gate | Verification and acceptance criteria |
|---|---|
| WS-G1 | Deterministic simulation: reproduce 12 MB example and tail-aware 1.375 s ideal result within simulator tolerance. |
| WS-G2 | Fast/slow path tests at 2:1, 8:1 and 100:1 ratios; compare fixed, naive pull, tail-aware and fastest-only baselines. |
| WS-G3 | Vary path speeds during transfer; scheduler adapts without unbounded queues or rapid oscillation. |
| WS-G4 | Disconnect a path mid-chunk, expire its lease, retry elsewhere; final file hash matches source. |
| WS-G5 | Deliver two valid copies concurrently and late acknowledgements; exactly one logical durable commit and correct progress. |
| WS-G6 | Inject corrupt duplicate, lost acknowledgement, process crash and disk-full events; recover safely with no silent corruption. |
| WS-G7 | Verify global memory/credit limits and hedge budgets under concurrent large and small files. |
| WS-G8 | Verify offline operation with WAN disconnected and mobile data disabled; only authorized reachable local paths are used. |
| WS-G9 | Benchmark tail latency, aggregate goodput, CPU, disk I/O, retransmitted bytes and fairness; enable hedging by default only if measured benefit justifies cost. |
| WS-G10 | Validate network consent, metered restrictions and no automatic cellular activation. |

**Architecture decision ADR-WS-01:** Choose a shared pull-based scheduler with tail-aware dispatch over fixed per-path allocation. Add bounded hedged transfers only after P0 durability and idempotency are proven. Reject unconditional duplicate transmission and permanent chunk ownership by network workers.

**SDLC integration:** Add WS-01–WS-08 to the SRS and traceability matrix, update HLD/LLD scheduler and receiver commit interfaces, add duplicate-write and stale-lease threats to the threat model, and record benchmark results before release. Implement deterministic Rust scheduler tests first, then two-laptop offline Ethernet/Wi-Fi experiments, then hotspot experiments with compatible adapters. All gates remain planned, not passed.

---

## 59. Specification Changelog

| Date | Version | Author / Agent | Changes |
|---|---|---|---|
| 2026-12-20 | 1.1 | Refinement Pass | Confirmed authoritative technical decisions table (NexFuse, port `45870`, `4 MiB` chunks, `64 KiB` small-file threshold, `1 MiB` batch payload, `4` in-flight chunks/path, `64 MiB` buffer budget, `rusqlite`, Rust stable, Tokio, `rustls`, BLAKE3, Tauri 2 + React + TypeScript, Modular Monolith + Hexagonal Architecture, Windows 11 x86-64 first, FIFO → DRR scheduling, Smart Auto default mode, ₹0 budget, zero internet dependency for LAN). Resolved chunk size conflict (§5 8 MiB → 4 MiB). Resolved database crate conflict (§6/§17 SQLx → `rusqlite`). Consolidated Cargo workspace across §7, §38, and §44 into 7 crates (`nexfuse-core`, `nexfuse-platform`, `nexfuse-network`, `nexfuse-storage`, `nexfuse-turbo`, `nexfuse-transfer`, `nexfuse-cli`). Standardized transfer mode names across §4, §31, §38, and §46. Updated §12 commands to target the workspace. Updated §15 open decisions to reflect locked items. Reconciled §35 documentation repository tree with the full SDLC `docs/` layout. |
| 2026-12-20 | 1.0 | Initial Blueprint | Original 58-section proposed product and technical specification. |
