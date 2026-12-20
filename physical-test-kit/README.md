# NexFuse Physical Two-Laptop Test Kit

**Status:** **NOT RUN** (prepared for future physical Wi-Fi + Ethernet testing).  
**Zero-cost & safety policy:** These scripts **never** modify routing tables, firewall policies, or adapter settings.

## Included Scripts
- `diagnostics.ps1` — Lists adapters, interface indices, IPv4/IPv6 addresses, link speeds, and tests receiver TCP reachability on port `45870`.
- `generate-test-data.ps1` — Checks free disk space and creates a deterministic test file (`100 MiB`, `1 GiB`, or `10 GiB`).
- `receiver.ps1` — Starts `nexfuse.exe multipath-receive` and prints the pinned SHA-256 certificate fingerprint.
- `sender.ps1` — Runs Wi-Fi-only, Ethernet-only, or combined Wi-Fi + Ethernet (`--path-map`), records `Get-NetAdapterStatistics` byte deltas, and exports JSON & CSV results.
- `results-template.md` — Template for recording verified physical results honestly (even if aggregation shows no gain).

## Step-by-Step Two-Laptop Runbook
1. Copy `nexfuse.exe` (`target\release\nexfuse.exe`) and this `physical-test-kit/` folder to both Windows 11 laptops.
2. On **both** laptops, run:
   ```powershell
   .\diagnostics.ps1
   ```
   Record each laptop's Wi-Fi IP + `IfIndex` and Ethernet IP + `IfIndex`.
3. On **Receiver laptop**, run:
   ```powershell
   .\receiver.ps1 -DestDir D:\NexFuseReceived -BindIp 0.0.0.0 -Port 45870
   ```
   Copy the printed 64-character `FINGERPRINT`.
4. On **Sender laptop**, generate a test file (e.g. `1 GiB`):
   ```powershell
   .\generate-test-data.ps1 -Path .\test_1gb.bin -SizeMiB 1024
   ```
5. Run baseline Wi-Fi-only, Ethernet-only, and combined Wi-Fi + Ethernet:
   ```powershell
   .\sender.ps1 -File .\test_1gb.bin -To RECEIVER_WIFI_IP -Fingerprint <FP> `
     -PathMap "WIFI_SRC_IP%WIFI_IDX=RECEIVER_WIFI_IP:45870" `
     -PathMap "ETH_SRC_IP%ETH_IDX=RECEIVER_ETH_IP:45870" `
     -Label "combined-wifi-eth"
   ```
6. Confirm both physical adapter counters increased and BLAKE3 digests match identically.
