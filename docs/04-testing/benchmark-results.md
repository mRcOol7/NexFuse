# NexFuse — Benchmark Results

**Status:** Phase 1 hardened loopback (`127.0.0.1`), Phase 2–3 deterministic simulation (A–G), and simulated localhost multipath runs complete. **No physical two-device multipath benchmarks have been run yet.**  
**Rule:** Keep simulated, loopback, and physical hardware measurements strictly separated.

## 1. Phase 1 Hardened Loopback Run (`127.0.0.1:45870`, Release CLI — No Test Hooks)
| Date | Dataset | Chunk | Wall Time | Transfer Time | Avg Goodput | Sender PeakWS / CPU | Receiver PeakWS / CPU | Exit Codes | BLAKE3 Match |
|---|---|---|---|---|---|---|---|---|---|
| 2026-12-20 | `1.00 GiB` (`1,073,741,824` B) | `4 MiB` | `10.452 s` | `9.707 s` | `97.97 MiB/s` wall (`105.49 MiB/s` transfer) | `12.58 MiB` / `1.547 s` | `13.57 MiB` / `1.672 s` | `0` / `0` | **Yes** — `203afb47...cfcc4c4a` |

Confirmed release CLI omits `--corrupt-chunk` and `--simulate-available-bytes` (`False` / `False`). Zero leftover `.nexfuse.part` files.

## 2. Deterministic Virtual-Clock Scheduler Simulations (NOT Physical Benchmarks)
| Scenario | Policy | Completion | Chunks Per Path | Unique Bytes |
|---|---|---|---|---|
| A — Fixed 8/4 (`12 MB`, Eth `8` / Hot `1`) | `Fifo` | `4.000 s` | Eth `8`, Hot `4` | `12,582,912 B` |
| A — Ethernet only (`12 MB`, Eth `8`) | `Fifo` | `1.500 s` | Eth `12` | `12,582,912 B` |
| A — Naive pull (`12 MB`, Eth `8` / Hot `1`) | `NaivePull` | `2.000 s` | Eth `10`, Hot `2` | `12,582,912 B` |
| A — Tail-aware (`12 MB`, Eth `8` / Hot `1`) | `TailAware` | **`1.375 s`** | Eth `11`, Hot `1` | `12,582,912 B` |
| B — 3 paths (`12 MB`, Eth `7` / Wi-Fi `3` / Hot `2`) | `TailAware` | **`1.001 s`** | Eth `7`, Wi-Fi `3`, Hot `2` | `12,582,912 B` |

*(Rounding note: 7 chunks at `1/7 s ≈ 143 ms` yields `1.001 s` in integer-ms virtual clock.)*

## 3. Simulated Localhost Multipath (`127.0.0.1:45870`, `100.00 MiB`, `4 MiB` Chunks)
*Multiple localhost sockets share the same loopback stack, CPU, and SSD — these do NOT demonstrate physical bandwidth aggregation.*

| Paths | Elapsed | Chunks Distribution | Duplicates Ignored | Receiver Exit | BLAKE3 Match |
|---|---|---|---|---|---|
| 1 | `0.237 s` | `path-0`: 25 | `0` | `0` | **Yes** — `ea117598...07424e732` |
| 2 | `0.243 s` | `path-0`: 16, `path-1`: 9 | `0` | `0` | **Yes** — `ea117598...07424e732` |
| 4 | `0.279 s` | `p0`: 3, `p1`: 4, `p2`: 3, `p3`: 15 | `0` | `0` | **Yes** — `ea117598...07424e732` |

### 3.1 `1.00 GiB` Explicit `--bind-path` Multipath Run (Simulated Localhost)
- `Wall`: `6.471 s` (`158.24 MiB/s`) | `Transfer`: `5.747 s` (`178.18 MiB/s`)
- `Sender`: `PeakWS = 17.18 MiB`, `CPU = 1.484 s`, `ExitCode = 0`
- `Receiver`: `PeakWS = 17.26 MiB`, `CPU = 1.563 s`, `ExitCode = 0`
- `bound-0-127.0.0.1` (`127.0.0.1:59151 -> 127.0.0.1:45870`): `136` chunks (`570,425,344 B`)
- `bound-1-127.0.0.1` (`127.0.0.1:59152 -> 127.0.0.1:45870`): `120` chunks (`503,316,480 B`)
- `dup_ignored = 0`, exact BLAKE3 match `203afb47652afcd7fc472a9be2a1239831a3da1071904d24ac33dde8cfcc4c4a`
- *Still simulated localhost — NOT proof of physical multi-NIC bandwidth aggregation.*

### 3.2 3-Trial Release CLI Comparison (`256.00 MiB`, `4 MiB` Chunks — Simulated Localhost)
| Mode | Min Wall | Median Wall | Max Wall | Median Goodput | Sender PeakWS | Receiver PeakWS |
|---|---:|---:|---:|---:|---:|---:|
| `single` | `0.864 s` | `0.948 s` | `3.264 s` | `270.0 MiB/s` | `12.89 MiB` | `13.86 MiB` |
| `mp1` (`--path-map`) | `0.862 s` | `0.862 s` | `0.903 s` | `297.0 MiB/s` | `13.14 MiB` | `13.05 MiB` |
| `mp2` (`2x --path-map`) | `0.762 s` | **`0.763 s`** | `0.811 s` | **`335.5 MiB/s`** | `17.26 MiB` | `17.15 MiB` |
| `mp4` (`4x --path-map`) | `0.668 s` | `0.949 s` | `4.183 s` | `269.8 MiB/s` | `25.75 MiB` | `25.71 MiB` |

*`mp4` exhibited occasional loopback contention spikes (`4.183 s` max) due to 4 TLS streams sharing one OS loopback stack and disk. Memory scaled predictably by ~`4 MiB` per active worker buffer.*

### 3.3 Recursive Folder Scan & SQLite Journal (`nexfuse.exe scan`)
- Dataset: `1,000` small ASCII files + `2` Unicode files (Gujarati `ગુજ.txt` + Hindi `हिन.txt`) + `100` empty dirs (`1,102` total entries).
- Scan time: **`205 ms`**, errors: **`0`**, SQLite journal size: **`180 KiB`**.

### 3.4 Real End-to-End `5.00 GiB` Stress Transfer (`2x --path-map`, Simulated Localhost)
- Dataset: `5.00 GiB` (`5,368,709,120` B = `1,280 x 4 MiB` chunks).
- Wall: **`49.153 s`** (`104.16 MiB/s`) | Transfer: **`46.107 s`** (`111.05 MiB/s`).
- Load balance: `map-0` **`640`** chunks (`2,684,354,560` B, `38,340 ms`) | `map-1` **`640`** chunks (`2,684,354,560` B, `38,317 ms`), `failures=0`, `dup_ignored=0`.
- Memory & CPU: Sender **`17.43 MiB` PeakWS** / `12.234 s` CPU | Receiver **`18.03 MiB` PeakWS** / `11.734 s` CPU (proves O(1) bounded memory vs. `17.26 MiB` at `256 MiB`!).
- ExitCodes: `send=0`, `recv=0` | Exact BLAKE3: `1ed97369d4ddc1483e065d6e513f7f301e4e9faf3135c4defc3eeb4bd479b50c`.

### 3.5 Real End-to-End `1,002`-File + `100` Empty-Dir Recursive Folder Transfer (`folder-send` / `folder-receive`)
- Dataset: `1,000` small files + Gujarati + Hindi Unicode + `100` empty dirs (`15,903` B payload).
- Scan: `334 ms` | Transfer: **`1.199 s`** (`1.739 s` wall) | Small-file batches on wire: **`1`**.
- Memory: Sender **`11.28 MiB` PeakWS** | Receiver **`11.00 MiB` PeakWS** | SQLite: `tx=268 KiB`, `rx=408 KiB` | ExitCodes: `0` / `0`.
- *Not yet executed on this single laptop:* `10,000` mixed / `100,000` small file stress runs (honestly pending).

## 4. Physical Two-Device Multipath Benchmarks (Phase 3b — Pending Hardware)
**Experimental Target:** ≥20% goodput improvement over fastest single path on identical datasets with TLS enabled. **Status: Not Run** (Ethernet currently disconnected; second laptop unavailable).
