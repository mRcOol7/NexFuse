//! Headless NexFuse CLI (single-path TLS, multipath `PATH_JOIN`, adapters, capabilities, simulator).

use clap::{Parser, Subcommand};
use nexfuse_core::{
    format_bytes, DEFAULT_CHUNK_SIZE, DEFAULT_PORT, DEFAULT_STORAGE_SAFETY_MARGIN, PROTOCOL_VERSION,
};
use nexfuse_network::{current_platform, enumerate_adapters};
use nexfuse_platform::wifi::{list_wifi_interfaces, scan_wifi_networks};
use nexfuse_storage::journal::{TransferJournal, TransferLifecycleState};
use nexfuse_storage::manifest::scan_tree_into_journal;
use nexfuse_transfer::discovery::{
    build_local_beacon, discover_peers, send_discovery_beacon, VisibilityMode,
};
use nexfuse_transfer::folder::{
    receive_folder, send_folder, FolderReceiveOptions, FolderSendOptions,
};
use nexfuse_transfer::multipath::{
    receive_multipath, send_multipath, MultipathReceiveOptions, MultipathSendOptions,
    MultipathWorkerSpec,
};
use nexfuse_transfer::pairing::TrustedDeviceStore;
use nexfuse_transfer::single_path::{
    receive_once, send_file, ProgressUpdate, ReceiveOptions, SendOptions,
};
use nexfuse_turbo::scheduler::SchedulingPolicy;
use nexfuse_turbo::simulator::{run_scenario_a, run_scenario_b};
use std::io::{self, Write};
use std::net::SocketAddr;
use std::path::PathBuf;

#[derive(Debug, Parser)]
#[command(name = "nexfuse", about = "Offline-first multipath file transfer CLI")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// Print compiled defaults and platform capability flags.
    Info,
    /// Print runtime OS network capabilities reported honestly.
    Capabilities,
    /// Enumerate local network adapters using official OS APIs (read-only).
    Adapters,
    /// Run deterministic virtual-clock scheduler simulations (Scenarios A & B; NOT real benchmarks).
    Simulate,
    /// Listen for one authenticated single-path TLS transfer.
    Receive {
        #[arg(long)]
        dest: PathBuf,
        #[arg(long, default_value = "127.0.0.1")]
        bind: String,
        #[arg(long, default_value_t = DEFAULT_PORT)]
        port: u16,
        #[arg(long, default_value_t = false)]
        overwrite: bool,
        #[arg(long, default_value_t = false, conflicts_with = "auto_reject")]
        auto_accept: bool,
        #[arg(long, default_value_t = false)]
        auto_reject: bool,
        #[arg(long, default_value_t = DEFAULT_STORAGE_SAFETY_MARGIN)]
        safety_margin: u64,
        #[cfg(feature = "test-hooks")]
        #[arg(long)]
        simulate_available_bytes: Option<u64>,
    },
    /// Send a single file using pinned TLS and 4 MiB chunks.
    Send {
        #[arg(long)]
        file: PathBuf,
        #[arg(long)]
        to: String,
        #[arg(long, default_value_t = DEFAULT_PORT)]
        port: u16,
        #[arg(long)]
        fingerprint: String,
        #[arg(long, default_value_t = DEFAULT_CHUNK_SIZE)]
        chunk_size: usize,
        #[cfg(feature = "test-hooks")]
        #[arg(long)]
        corrupt_chunk: Option<u64>,
    },
    /// Listen for one authenticated multipath TLS session (`PATH_JOIN` data streams).
    MultipathReceive {
        #[arg(long)]
        dest: PathBuf,
        #[arg(long, default_value = "127.0.0.1")]
        bind: String,
        #[arg(long, default_value_t = DEFAULT_PORT)]
        port: u16,
        #[arg(long, default_value_t = false)]
        overwrite: bool,
        #[arg(long, default_value_t = false)]
        auto_accept: bool,
        #[arg(long, default_value_t = DEFAULT_STORAGE_SAFETY_MARGIN)]
        safety_margin: u64,
        /// Optional SQLite journal enabling live pause/cancel & crash recovery.
        #[arg(long)]
        journal: Option<PathBuf>,
        /// Resume an interrupted transfer using the existing journal and `.nexfuse.part` file.
        #[arg(long, default_value_t = false)]
        resume: bool,
    },
    /// Send a single file over N concurrent `PATH_JOIN` TLS connections (per-path stats printed).
    MultipathSend {
        #[arg(long)]
        file: PathBuf,
        #[arg(long)]
        to: String,
        #[arg(long, default_value_t = DEFAULT_PORT)]
        port: u16,
        #[arg(long)]
        fingerprint: String,
        #[arg(long, default_value_t = 2)]
        paths: usize,
        /// Explicit source binding(s) in the form `IP` or `IP%IFINDEX` (repeatable, no fallback).
        #[arg(long = "bind-path")]
        bind_paths: Vec<String>,
        /// Explicit per-path endpoint mapping `SRC_IP[%IFINDEX]=DST_IP[:PORT]` (repeatable).
        #[arg(long = "path-map")]
        path_maps: Vec<String>,
        /// Optional stable transfer ID (must match receiver journal when resuming).
        #[arg(long)]
        transfer_id: Option<String>,
        #[arg(long, default_value_t = DEFAULT_CHUNK_SIZE)]
        chunk_size: usize,
        /// Per-path throttle in bytes/sec for deterministic interruption testing (test-hooks only).
        #[cfg(feature = "test-hooks")]
        #[arg(long)]
        throttle_bps: Option<f64>,
    },
    /// Manage persisted SQLite transfer records (`list`, `show`, `pause`, `cancel`, `history`).
    Transfers {
        #[arg(long, default_value = "nexfuse_journal.db")]
        journal: PathBuf,
        #[command(subcommand)]
        action: TransferAction,
    },
    /// Scan a folder recursively into a SQLite manifest index (empty dirs, zero-byte, Unicode).
    Scan {
        #[arg(long)]
        dir: PathBuf,
        #[arg(long, default_value = "nexfuse_journal.db")]
        journal: PathBuf,
        #[arg(long, default_value = "scan-preview")]
        transfer_id: String,
    },
    /// Receive a complete recursive folder hierarchy over pinned TLS (no ZIP staging).
    FolderReceive {
        #[arg(long)]
        dest: PathBuf,
        #[arg(long, default_value = "127.0.0.1")]
        bind: String,
        #[arg(long, default_value_t = DEFAULT_PORT)]
        port: u16,
        #[arg(long, default_value = "nexfuse_rx_journal.db")]
        journal: PathBuf,
        #[arg(long, default_value_t = false)]
        auto_accept: bool,
        #[arg(long, default_value_t = DEFAULT_STORAGE_SAFETY_MARGIN)]
        safety_margin: u64,
    },
    /// Send a complete recursive folder hierarchy over pinned TLS using small-file batching + 4 MiB chunks.
    FolderSend {
        #[arg(long)]
        dir: PathBuf,
        #[arg(long)]
        to: String,
        #[arg(long, default_value_t = DEFAULT_PORT)]
        port: u16,
        #[arg(long)]
        fingerprint: String,
        #[arg(long, default_value = "nexfuse_tx_journal.db")]
        journal: PathBuf,
        #[arg(long, default_value_t = 1)]
        paths: usize,
        #[arg(long = "path-map")]
        path_maps: Vec<String>,
        #[arg(long, default_value_t = DEFAULT_CHUNK_SIZE)]
        chunk_size: usize,
    },
    /// Discover nearby NexFuse peers via local UDP multicast (untrusted hints only).
    Discover {
        #[arg(long, default_value_t = 1500)]
        timeout_ms: u64,
    },
    /// Send one local discovery beacon (no-op when visibility is `invisible`).
    Advertise {
        #[arg(long, default_value = "everyone")]
        visibility: String,
    },
    /// Manage paired/trusted/revoked/blocked devices in SQLite.
    Devices {
        #[arg(long, default_value = "nexfuse_trust.db")]
        store: PathBuf,
        #[command(subcommand)]
        action: DeviceAction,
    },
    /// Read-only Windows Native Wi-Fi and adapter manager commands.
    Networks {
        #[command(subcommand)]
        action: NetworkAction,
    },
}

#[derive(Debug, Subcommand)]
enum DeviceAction {
    List,
    Add {
        #[arg(long)]
        id: String,
        #[arg(long)]
        name: String,
        #[arg(long)]
        fingerprint: String,
    },
    Revoke {
        #[arg(long)]
        id: String,
    },
    Block {
        #[arg(long)]
        id: String,
    },
    Remove {
        #[arg(long)]
        id: String,
    },
}

#[derive(Debug, Subcommand)]
enum NetworkAction {
    List,
    Scan,
    Status,
    Capabilities,
}

#[derive(Debug, Subcommand)]
enum TransferAction {
    /// List transfers (optionally filtered by lifecycle state).
    List {
        #[arg(long)]
        state: Option<String>,
    },
    /// Show details and durable chunk progress for a transfer.
    Show {
        #[arg(long)]
        id: String,
    },
    /// Transition an active transfer to Paused.
    Pause {
        #[arg(long)]
        id: String,
    },
    /// Cancel a transfer (optionally deleting only app-owned journal metadata).
    Cancel {
        #[arg(long)]
        id: String,
        #[arg(long, default_value_t = false)]
        delete_metadata: bool,
    },
    /// Mark a paused/interrupted/failed transfer as Recovering for retry.
    Retry {
        #[arg(long)]
        id: String,
    },
    /// Verify the BLAKE3 hash of a completed transfer file against the journal.
    Verify {
        #[arg(long)]
        id: String,
        #[arg(long)]
        file: PathBuf,
    },
    /// Show completed/cancelled/failed transfer history.
    History,
}

fn print_progress(label: &str, p: &ProgressUpdate) {
    let pct = if p.total_bytes == 0 {
        100.0
    } else {
        (p.bytes_done as f64 / p.total_bytes as f64) * 100.0
    };
    eprintln!(
        "[{label}] {pct:5.1}% ({} / {})  {:.2} MiB/s  ETA {:.1}s",
        format_bytes(p.bytes_done),
        format_bytes(p.total_bytes),
        p.speed_mib_per_sec,
        p.eta_seconds
    );
}

fn prompt_approval(
    offer: &nexfuse_transfer::single_path::TransferOffer,
    auto: bool,
    reject: bool,
) -> bool {
    println!(
        "Incoming offer from '{}' -> '{}' ({}) [available: {}] blake3={}",
        offer.peer_name,
        offer.file_name,
        format_bytes(offer.size_bytes),
        format_bytes(offer.available_bytes),
        offer.expected_blake3
    );
    if auto {
        return true;
    }
    if reject {
        return false;
    }
    print!("Accept transfer? [y/N]: ");
    let _ = io::stdout().flush();
    let mut line = String::new();
    io::stdin().read_line(&mut line).is_ok()
        && matches!(line.trim().to_ascii_lowercase().as_str(), "y" | "yes")
}

fn parse_target(to: &str, port: u16) -> Result<SocketAddr, String> {
    let s = if to.contains(':') {
        to.to_string()
    } else {
        format!("{to}:{port}")
    };
    s.parse::<SocketAddr>()
        .map_err(|e| format!("invalid target address '{s}': {e}"))
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();
    let cli = Cli::parse();

    let exit_code = match cli.command {
        Commands::Info => {
            let caps = current_platform();
            println!(
                "NexFuse v{} (protocol v{}, port {}, chunk {} MiB, os {}, bind={}, enum={}, wifi_scan={}, metered={})",
                env!("CARGO_PKG_VERSION"),
                PROTOCOL_VERSION,
                DEFAULT_PORT,
                DEFAULT_CHUNK_SIZE / (1024 * 1024),
                caps.os_name,
                caps.supports_interface_binding,
                caps.supports_adapter_enumeration,
                caps.supports_wifi_scan,
                caps.supports_metered_detection,
            );
            0
        }
        Commands::Capabilities => {
            let caps = current_platform();
            println!("OS:                     {}", caps.os_name);
            println!(
                "Adapter enumeration:    {}",
                caps.supports_adapter_enumeration
            );
            println!(
                "Interface binding:      {}",
                caps.supports_interface_binding
            );
            println!("Wi-Fi scan (planned):   {}", caps.supports_wifi_scan);
            println!(
                "Metered detection (P1): {}",
                caps.supports_metered_detection
            );
            0
        }
        Commands::Adapters => match enumerate_adapters() {
            Ok(list) => {
                println!(
                    "{:<18} {:<16} {:<6} {:<6} {:<12} {:<10} IPv4",
                    "Name", "Kind", "Idx", "Up", "LinkMbps", "Metered"
                );
                for a in list {
                    let mbps = if a.link_speed_bps == u64::MAX {
                        "unknown".to_string()
                    } else {
                        format!("{:.1}", a.link_speed_bps as f64 / 1_000_000.0)
                    };
                    let ips: Vec<String> = a.ipv4_addresses.iter().map(|i| i.to_string()).collect();
                    println!(
                        "{:<18} {:<16?} {:<6} {:<6} {:<12} {:<10?} {}",
                        a.friendly_name,
                        a.kind,
                        a.interface_index,
                        a.is_up,
                        mbps,
                        a.metered,
                        ips.join(", ")
                    );
                }
                0
            }
            Err(e) => {
                eprintln!("Error: {e}");
                1
            }
        },
        Commands::Simulate => {
            println!("=== Deterministic Virtual-Clock Simulation (NOT physical benchmarks) ===");
            println!("\nScenario A: 12 MB file, 1 MB chunks, Ethernet 8 MB/s, Hotspot 1 MB/s");
            for r in run_scenario_a() {
                println!(
                    "  {:<18} {:<12} time={:.3}s  chunks={:?}  unique={} B",
                    r.scenario,
                    r.policy,
                    r.completion_secs,
                    r.chunks_per_path,
                    r.unique_durable_bytes
                );
            }
            let b = run_scenario_b();
            println!("\nScenario B: 12 MB file, 1 MB chunks, Eth 7 / Wi-Fi 3 / Hotspot 2 MB/s");
            println!(
                "  {:<18} {:<12} time={:.3}s  chunks={:?}  unique={} B",
                b.scenario, b.policy, b.completion_secs, b.chunks_per_path, b.unique_durable_bytes
            );
            0
        }
        Commands::Receive {
            dest,
            bind,
            port,
            overwrite,
            auto_accept,
            auto_reject,
            safety_margin,
            #[cfg(feature = "test-hooks")]
            simulate_available_bytes,
        } => {
            let addr: SocketAddr = match format!("{bind}:{port}").parse() {
                Ok(a) => a,
                Err(e) => {
                    eprintln!("Error: invalid bind address '{bind}:{port}': {e}");
                    std::process::exit(1);
                }
            };
            let device_name =
                std::env::var("COMPUTERNAME").unwrap_or_else(|_| "nexfuse-receiver".into());
            let opts = ReceiveOptions {
                bind_addr: addr,
                dest_dir: dest,
                device_name,
                overwrite,
                safety_margin,
                #[cfg(feature = "test-hooks")]
                simulated_available_bytes: simulate_available_bytes,
                subject_alt_names: vec!["localhost".into(), "127.0.0.1".into(), bind],
            };
            match receive_once(
                opts,
                |bound, fp| {
                    println!("READY {bound}");
                    println!("FINGERPRINT {fp}");
                    let _ = io::stdout().flush();
                },
                |offer| prompt_approval(offer, auto_accept, auto_reject),
                |p| print_progress("RECV", &p),
            )
            .await
            {
                Ok(r) => {
                    println!(
                        "COMPLETE {} ({}) in {:.3}s blake3={}",
                        r.output_path.display(),
                        format_bytes(r.bytes_received),
                        r.elapsed_secs,
                        r.verified_blake3
                    );
                    0
                }
                Err(e) => {
                    eprintln!("Error: {e}");
                    1
                }
            }
        }
        Commands::Send {
            file,
            to,
            port,
            fingerprint,
            chunk_size,
            #[cfg(feature = "test-hooks")]
            corrupt_chunk,
        } => {
            let target_addr = match parse_target(&to, port) {
                Ok(a) => a,
                Err(e) => {
                    eprintln!("Error: {e}");
                    std::process::exit(1);
                }
            };
            let opts = SendOptions {
                target_addr,
                server_name: target_addr.ip().to_string(),
                expected_fingerprint: fingerprint,
                file_path: file,
                device_name: std::env::var("COMPUTERNAME")
                    .unwrap_or_else(|_| "nexfuse-sender".into()),
                chunk_size,
                #[cfg(feature = "test-hooks")]
                corrupt_chunk_index: corrupt_chunk,
            };
            match send_file(opts, |p| print_progress("SEND", &p)).await {
                Ok(r) => {
                    println!(
                        "SENT {} in {:.3}s blake3={}",
                        format_bytes(r.bytes_sent),
                        r.elapsed_secs,
                        r.verified_blake3
                    );
                    0
                }
                Err(e) => {
                    eprintln!("Error: {e}");
                    1
                }
            }
        }
        Commands::MultipathReceive {
            dest,
            bind,
            port,
            overwrite,
            auto_accept,
            safety_margin,
            journal,
            resume,
        } => {
            let addr: SocketAddr = match format!("{bind}:{port}").parse() {
                Ok(a) => a,
                Err(e) => {
                    eprintln!("Error: invalid bind address '{bind}:{port}': {e}");
                    std::process::exit(1);
                }
            };
            let opts = MultipathReceiveOptions {
                bind_addr: addr,
                dest_dir: dest,
                device_name: std::env::var("COMPUTERNAME")
                    .unwrap_or_else(|_| "nexfuse-receiver".into()),
                overwrite,
                safety_margin,
                subject_alt_names: vec!["localhost".into(), "127.0.0.1".into(), bind],
                journal_path: journal,
                resume,
            };
            match receive_multipath(
                opts,
                |bound, fp| {
                    println!("READY {bound}");
                    println!("FINGERPRINT {fp}");
                    let _ = io::stdout().flush();
                },
                |offer| prompt_approval(offer, auto_accept, false),
            )
            .await
            {
                Ok(r) => {
                    println!(
                        "COMPLETE {} ({}) reused={}B chunks={} dup_ignored={} in {:.3}s blake3={}",
                        r.output_path.display(),
                        format_bytes(r.bytes_received),
                        r.reused_bytes,
                        r.unique_chunks,
                        r.duplicate_chunks_ignored,
                        r.elapsed_secs,
                        r.verified_blake3
                    );
                    0
                }
                Err(e) => {
                    eprintln!("Error: {e}");
                    1
                }
            }
        }
        Commands::MultipathSend {
            file,
            to,
            port,
            fingerprint,
            paths,
            bind_paths,
            path_maps,
            transfer_id,
            chunk_size,
            #[cfg(feature = "test-hooks")]
            throttle_bps,
        } => {
            let target_addr = match parse_target(&to, port) {
                Ok(a) => a,
                Err(e) => {
                    eprintln!("Error: {e}");
                    std::process::exit(1);
                }
            };
            let specs: Vec<MultipathWorkerSpec> = if !path_maps.is_empty() {
                let mut parsed = Vec::with_capacity(path_maps.len());
                for (i, raw) in path_maps.iter().enumerate() {
                    let Some((src_part, dst_part)) = raw.split_once('=') else {
                        eprintln!(
                            "Error: --path-map must be SRC_IP[%IFINDEX]=DST_IP[:PORT], got '{raw}'"
                        );
                        std::process::exit(1);
                    };
                    let mut sp = src_part.split('%');
                    let ip_str = sp.next().unwrap_or(src_part);
                    let bind_ip: std::net::IpAddr = match ip_str.parse() {
                        Ok(ip) => ip,
                        Err(e) => {
                            eprintln!("Error: invalid source IP in --path-map '{raw}': {e}");
                            std::process::exit(1);
                        }
                    };
                    let interface_index = match sp.next() {
                        Some(s) => match s.parse::<u32>() {
                            Ok(v) => Some(v),
                            Err(e) => {
                                eprintln!(
                                    "Error: invalid interface index in --path-map '{raw}': {e}"
                                );
                                std::process::exit(1);
                            }
                        },
                        None => None,
                    };
                    let dst_addr = match parse_target(dst_part, port) {
                        Ok(a) => a,
                        Err(e) => {
                            eprintln!("Error: invalid destination in --path-map '{raw}': {e}");
                            std::process::exit(1);
                        }
                    };
                    parsed.push(MultipathWorkerSpec {
                        path_id: format!("map-{i}-{ip_str}"),
                        bind_ip: Some(bind_ip),
                        interface_index,
                        target_addr: Some(dst_addr),
                        #[cfg(feature = "test-hooks")]
                        throttle_bps,
                        #[cfg(not(feature = "test-hooks"))]
                        throttle_bps: None,
                        latency_ms: 0,
                        fail_after_chunks: None,
                    });
                }
                parsed
            } else if bind_paths.is_empty() {
                (0..paths.max(1))
                    .map(|i| MultipathWorkerSpec {
                        path_id: format!("path-{i}"),
                        bind_ip: None,
                        interface_index: None,
                        target_addr: None,
                        throttle_bps: None,
                        latency_ms: 0,
                        fail_after_chunks: None,
                    })
                    .collect()
            } else {
                let mut parsed = Vec::with_capacity(bind_paths.len());
                for (i, raw) in bind_paths.iter().enumerate() {
                    let mut parts = raw.split('%');
                    let ip_str = parts.next().unwrap_or(raw);
                    let bind_ip: std::net::IpAddr = match ip_str.parse() {
                        Ok(ip) => ip,
                        Err(e) => {
                            eprintln!("Error: invalid --bind-path IP '{raw}': {e}");
                            std::process::exit(1);
                        }
                    };
                    let interface_index = match parts.next() {
                        Some(idx_s) => match idx_s.parse::<u32>() {
                            Ok(v) => Some(v),
                            Err(e) => {
                                eprintln!(
                                    "Error: invalid --bind-path interface index '{raw}': {e}"
                                );
                                std::process::exit(1);
                            }
                        },
                        None => None,
                    };
                    parsed.push(MultipathWorkerSpec {
                        path_id: format!("bound-{i}-{ip_str}"),
                        bind_ip: Some(bind_ip),
                        interface_index,
                        target_addr: None,
                        throttle_bps: None,
                        latency_ms: 0,
                        fail_after_chunks: None,
                    });
                }
                parsed
            };
            let opts = MultipathSendOptions {
                target_addr,
                server_name: target_addr.ip().to_string(),
                expected_fingerprint: fingerprint,
                file_path: file,
                device_name: std::env::var("COMPUTERNAME")
                    .unwrap_or_else(|_| "nexfuse-sender".into()),
                chunk_size,
                policy: SchedulingPolicy::TailAware,
                paths: specs,
                transfer_id,
            };
            match send_multipath(opts).await {
                Ok(r) => {
                    println!(
                        "MULTIPATH SENT tid={} {} reused={}B sent={}B in {:.3}s blake3={}",
                        r.transfer_id,
                        format_bytes(r.bytes_sent),
                        r.reused_bytes,
                        r.retransmitted_bytes,
                        r.elapsed_secs,
                        r.verified_blake3
                    );
                    for m in r.per_path {
                        println!(
                            "  path={} local={} remote={} chunks={} bytes={} failures={} elapsed={}ms",
                            m.path_id,
                            m.local_addr.as_deref().unwrap_or("-"),
                            m.remote_addr.as_deref().unwrap_or("-"),
                            m.chunks_completed,
                            m.bytes_transferred,
                            m.failures,
                            m.elapsed_ms
                        );
                    }
                    0
                }
                Err(e) => {
                    eprintln!("Error: {e}");
                    1
                }
            }
        }
        Commands::Transfers { journal, action } => {
            let j = match TransferJournal::open(&journal) {
                Ok(db) => db,
                Err(e) => {
                    eprintln!("Error: {e}");
                    std::process::exit(1);
                }
            };
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis() as i64)
                .unwrap_or(0);
            match action {
                TransferAction::List { state } => match j.list_transfers(state.as_deref()) {
                    Ok(rows) => {
                        for (tid, peer, dir, st, ts) in rows {
                            println!("{tid}  {dir}  {st:<18} peer={peer}  updated={ts}");
                        }
                        0
                    }
                    Err(e) => {
                        eprintln!("Error: {e}");
                        1
                    }
                },
                TransferAction::Show { id } => match j.transfer_summary(&id) {
                    Ok((entries, total_chunks, durable_chunks)) => {
                        println!(
                            "Transfer {id}: entries={entries} durable_chunks={durable_chunks}/{total_chunks}"
                        );
                        0
                    }
                    Err(e) => {
                        eprintln!("Error: {e}");
                        1
                    }
                },
                TransferAction::Pause { id } => {
                    match j.transition_state(&id, TransferLifecycleState::Paused, now) {
                        Ok(()) => {
                            println!("PAUSED {id}");
                            0
                        }
                        Err(e) => {
                            eprintln!("Error: {e}");
                            1
                        }
                    }
                }
                TransferAction::Cancel {
                    id,
                    delete_metadata,
                } => {
                    let res = if delete_metadata {
                        j.delete_transfer(&id)
                    } else {
                        j.transition_state(&id, TransferLifecycleState::Cancelled, now)
                    };
                    match res {
                        Ok(()) => {
                            println!("CANCELLED {id}");
                            0
                        }
                        Err(e) => {
                            eprintln!("Error: {e}");
                            1
                        }
                    }
                }
                TransferAction::Retry { id } => {
                    match j.set_transfer_state(
                        &id,
                        TransferLifecycleState::Recovering.as_str(),
                        now,
                    ) {
                        Ok(()) => {
                            println!("RETRYING {id}");
                            0
                        }
                        Err(e) => {
                            eprintln!("Error: {e}");
                            1
                        }
                    }
                }
                TransferAction::Verify { id, file } => match j.get_transfer_meta(&id) {
                    Ok(Some((_, expected_hash))) => {
                        match nexfuse_storage::hash_file_streaming(&file) {
                            Ok((sz, actual_hash)) if actual_hash == expected_hash => {
                                println!("VERIFIED {id} ({} bytes) blake3={actual_hash}", sz);
                                0
                            }
                            Ok((_, actual_hash)) => {
                                eprintln!(
                                    "MISMATCH {id}: expected={expected_hash} actual={actual_hash}"
                                );
                                1
                            }
                            Err(e) => {
                                eprintln!("Error: {e}");
                                1
                            }
                        }
                    }
                    Ok(None) => {
                        eprintln!("Error: unknown transfer_id '{id}'");
                        1
                    }
                    Err(e) => {
                        eprintln!("Error: {e}");
                        1
                    }
                },
                TransferAction::History => match j.list_transfers(None) {
                    Ok(rows) => {
                        for (tid, peer, dir, st, ts) in rows {
                            if matches!(
                                st.as_str(),
                                "Completed" | "PartiallyCompleted" | "Cancelled" | "Failed"
                            ) {
                                println!("{tid}  {dir}  {st:<18} peer={peer}  updated={ts}");
                            }
                        }
                        0
                    }
                    Err(e) => {
                        eprintln!("Error: {e}");
                        1
                    }
                },
            }
        }
        Commands::Scan {
            dir,
            journal,
            transfer_id,
        } => {
            let j = match TransferJournal::open(&journal) {
                Ok(db) => db,
                Err(e) => {
                    eprintln!("Error: {e}");
                    std::process::exit(1);
                }
            };
            let _ = j.upsert_transfer(
                &transfer_id,
                "local-scan",
                "send",
                "Scanning",
                "pending",
                None,
                0,
            );
            match scan_tree_into_journal(&dir, &transfer_id, DEFAULT_CHUNK_SIZE, &j) {
                Ok(r) => {
                    println!(
                        "SCAN {} files={} dirs={} empty_dirs={} zero_byte={} bytes={} symlinks_skipped={} errors={} elapsed={}ms",
                        dir.display(),
                        r.files,
                        r.directories,
                        r.empty_directories,
                        r.zero_byte_files,
                        r.total_bytes,
                        r.skipped_symlinks,
                        r.inaccessible_entries.len(),
                        r.elapsed_ms
                    );
                    0
                }
                Err(e) => {
                    eprintln!("Error: {e}");
                    1
                }
            }
        }
        Commands::FolderReceive {
            dest,
            bind,
            port,
            journal,
            auto_accept,
            safety_margin,
        } => {
            let addr: SocketAddr = match format!("{bind}:{port}").parse() {
                Ok(a) => a,
                Err(e) => {
                    eprintln!("Error: invalid bind address '{bind}:{port}': {e}");
                    std::process::exit(1);
                }
            };
            let opts = FolderReceiveOptions {
                bind_addr: addr,
                dest_dir: dest,
                journal_path: journal,
                safety_margin,
                subject_alt_names: vec!["localhost".into(), "127.0.0.1".into(), bind],
            };
            match receive_folder(
                opts,
                |bound, fp| {
                    println!("READY {bound}");
                    println!("FINGERPRINT {fp}");
                    let _ = io::stdout().flush();
                },
                |offer| {
                    println!(
                        "Incoming folder '{}' (files={}, dirs={}, size={}, available={})",
                        offer.root_name,
                        offer.total_files,
                        offer.total_dirs,
                        format_bytes(offer.total_bytes),
                        format_bytes(offer.available_bytes),
                    );
                    if auto_accept {
                        return true;
                    }
                    print!("Accept folder transfer? [y/N]: ");
                    let _ = io::stdout().flush();
                    let mut line = String::new();
                    io::stdin().read_line(&mut line).is_ok()
                        && matches!(line.trim().to_ascii_lowercase().as_str(), "y" | "yes")
                },
            )
            .await
            {
                Ok(r) => {
                    println!(
                        "FOLDER COMPLETE {} files={} dirs={} bytes={} batches={} elapsed={:.3}s",
                        r.output_root.display(),
                        r.files,
                        r.dirs,
                        r.bytes,
                        r.small_batches,
                        r.elapsed_secs
                    );
                    0
                }
                Err(e) => {
                    eprintln!("Error: {e}");
                    1
                }
            }
        }
        Commands::FolderSend {
            dir,
            to,
            port,
            fingerprint,
            journal,
            paths,
            path_maps,
            chunk_size,
        } => {
            let target_addr = match parse_target(&to, port) {
                Ok(a) => a,
                Err(e) => {
                    eprintln!("Error: {e}");
                    std::process::exit(1);
                }
            };
            let specs: Vec<MultipathWorkerSpec> = if !path_maps.is_empty() {
                let mut parsed = Vec::with_capacity(path_maps.len());
                for (i, raw) in path_maps.iter().enumerate() {
                    let Some((src_part, dst_part)) = raw.split_once('=') else {
                        eprintln!("Error: invalid --path-map '{raw}'");
                        std::process::exit(1);
                    };
                    let mut sp = src_part.split('%');
                    let ip_str = sp.next().unwrap_or(src_part);
                    let bind_ip: std::net::IpAddr = ip_str.parse().unwrap_or_else(|e| {
                        eprintln!("Error: invalid source IP '{raw}': {e}");
                        std::process::exit(1);
                    });
                    let interface_index = sp.next().and_then(|s| s.parse::<u32>().ok());
                    let dst_addr = parse_target(dst_part, port).unwrap_or_else(|e| {
                        eprintln!("Error: {e}");
                        std::process::exit(1);
                    });
                    parsed.push(MultipathWorkerSpec {
                        path_id: format!("folder-map-{i}-{ip_str}"),
                        bind_ip: Some(bind_ip),
                        interface_index,
                        target_addr: Some(dst_addr),
                        throttle_bps: None,
                        latency_ms: 0,
                        fail_after_chunks: None,
                    });
                }
                parsed
            } else {
                (0..paths.max(1))
                    .map(|i| MultipathWorkerSpec {
                        path_id: format!("folder-path-{i}"),
                        bind_ip: None,
                        interface_index: None,
                        target_addr: None,
                        throttle_bps: None,
                        latency_ms: 0,
                        fail_after_chunks: None,
                    })
                    .collect()
            };
            let opts = FolderSendOptions {
                target_addr,
                server_name: target_addr.ip().to_string(),
                expected_fingerprint: fingerprint,
                source_dir: dir,
                journal_path: journal,
                chunk_size,
                paths: specs,
            };
            match send_folder(opts).await {
                Ok(r) => {
                    println!(
                        "FOLDER SENT files={} dirs={} bytes={} batches={} drr_small={} drr_large={} scan={}ms elapsed={:.3}s",
                        r.files,
                        r.dirs,
                        r.bytes,
                        r.small_batches,
                        r.drr_small_dispatched,
                        r.drr_large_dispatched,
                        r.manifest_scan_ms,
                        r.elapsed_secs
                    );
                    for m in r.per_path {
                        println!(
                            "  path={} local={} remote={} items={} bytes={} failures={} elapsed={}ms",
                            m.path_id,
                            m.local_addr.as_deref().unwrap_or("-"),
                            m.remote_addr.as_deref().unwrap_or("-"),
                            m.chunks_completed,
                            m.bytes_transferred,
                            m.failures,
                            m.elapsed_ms
                        );
                    }
                    0
                }
                Err(e) => {
                    eprintln!("Error: {e}");
                    1
                }
            }
        }
        Commands::Discover { timeout_ms } => {
            match discover_peers(std::time::Duration::from_millis(timeout_ms)).await {
                Ok(peers) => {
                    if peers.is_empty() {
                        println!("No NexFuse peers discovered within {timeout_ms}ms.");
                    } else {
                        for p in peers {
                            println!(
                                "{}  {}  os={}  addr={}  port={}  fp_hint={}",
                                p.beacon.device_id,
                                p.beacon.display_name,
                                p.beacon.os,
                                p.source_addr.ip(),
                                p.beacon.transfer_port,
                                p.beacon.fingerprint_hint
                            );
                        }
                    }
                    0
                }
                Err(e) => {
                    eprintln!("Error: {e}");
                    1
                }
            }
        }
        Commands::Advertise { visibility } => {
            let mode = match VisibilityMode::parse(&visibility) {
                Some(m) => m,
                None => {
                    eprintln!(
                        "Error: invalid visibility '{visibility}' (use everyone|trusted|invisible)"
                    );
                    std::process::exit(1);
                }
            };
            let name = std::env::var("COMPUTERNAME").unwrap_or_else(|_| "nexfuse-device".into());
            let beacon = build_local_beacon(format!("dev-{name}"), name, "unpaired".into());
            match send_discovery_beacon(&beacon, mode).await {
                Ok(()) => {
                    println!("ADVERTISED (visibility={visibility})");
                    0
                }
                Err(e) => {
                    eprintln!("Error: {e}");
                    1
                }
            }
        }
        Commands::Devices { store, action } => {
            let db = match TrustedDeviceStore::open(&store) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("Error: {e}");
                    std::process::exit(1);
                }
            };
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis() as i64)
                .unwrap_or(0);
            match action {
                DeviceAction::List => match db.list() {
                    Ok(list) => {
                        for d in list {
                            println!(
                                "{}  {}  revoked={}  blocked={}  fp={}",
                                d.device_id,
                                d.display_name,
                                d.revoked,
                                d.blocked,
                                d.fingerprint_sha256
                            );
                        }
                        0
                    }
                    Err(e) => {
                        eprintln!("Error: {e}");
                        1
                    }
                },
                DeviceAction::Add {
                    id,
                    name,
                    fingerprint,
                } => match db.upsert_trusted(&id, &name, &fingerprint, now) {
                    Ok(()) => {
                        println!("TRUSTED {id}");
                        0
                    }
                    Err(e) => {
                        eprintln!("Error: {e}");
                        1
                    }
                },
                DeviceAction::Revoke { id } => match db.set_revoked(&id, true) {
                    Ok(()) => {
                        println!("REVOKED {id}");
                        0
                    }
                    Err(e) => {
                        eprintln!("Error: {e}");
                        1
                    }
                },
                DeviceAction::Block { id } => match db.set_blocked(&id, true) {
                    Ok(()) => {
                        println!("BLOCKED {id}");
                        0
                    }
                    Err(e) => {
                        eprintln!("Error: {e}");
                        1
                    }
                },
                DeviceAction::Remove { id } => match db.remove(&id) {
                    Ok(()) => {
                        println!("REMOVED {id}");
                        0
                    }
                    Err(e) => {
                        eprintln!("Error: {e}");
                        1
                    }
                },
            }
        }
        Commands::Networks { action } => match action {
            NetworkAction::List => match list_wifi_interfaces() {
                Ok(list) => {
                    for it in list {
                        println!("{}  state={}", it.description, it.state_code);
                    }
                    0
                }
                Err(e) => {
                    eprintln!("Error: {e}");
                    1
                }
            },
            NetworkAction::Scan => match scan_wifi_networks() {
                Ok(nets) => {
                    for n in nets {
                        println!(
                            "{:<24} signal={:>3}%  secured={}  connected={}  if={}",
                            n.ssid,
                            n.signal_quality_pct,
                            n.security_enabled,
                            n.is_connected,
                            n.interface_description
                        );
                    }
                    0
                }
                Err(e) => {
                    eprintln!("Error: {e}");
                    1
                }
            },
            NetworkAction::Status => match enumerate_adapters() {
                Ok(list) => {
                    for a in list {
                        println!(
                            "{:<20} {:?} up={} if={} ipv4={:?}",
                            a.friendly_name, a.kind, a.is_up, a.interface_index, a.ipv4_addresses
                        );
                    }
                    0
                }
                Err(e) => {
                    eprintln!("Error: {e}");
                    1
                }
            },
            NetworkAction::Capabilities => {
                let c = current_platform();
                println!(
                    "os={} enum={} bind={} wifi_scan={} metered={}",
                    c.os_name,
                    c.supports_adapter_enumeration,
                    c.supports_interface_binding,
                    c.supports_wifi_scan,
                    c.supports_metered_detection
                );
                0
            }
        },
    };

    if exit_code != 0 {
        std::process::exit(exit_code);
    }
}
