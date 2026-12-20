//! Headless NexFuse CLI (single-path TLS, multipath `PATH_JOIN`, adapters, capabilities, simulator).

use clap::{Parser, Subcommand};
use nexfuse_core::{
    format_bytes, DEFAULT_CHUNK_SIZE, DEFAULT_PORT, DEFAULT_STORAGE_SAFETY_MARGIN, PROTOCOL_VERSION,
};
use nexfuse_network::{current_platform, enumerate_adapters};
use nexfuse_transfer::multipath::{
    receive_multipath, send_multipath, MultipathReceiveOptions, MultipathSendOptions,
    MultipathWorkerSpec,
};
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
        #[arg(long, default_value_t = DEFAULT_CHUNK_SIZE)]
        chunk_size: usize,
    },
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
                        "COMPLETE {} ({}) chunks={} dup_ignored={} in {:.3}s blake3={}",
                        r.output_path.display(),
                        format_bytes(r.bytes_received),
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
            chunk_size,
        } => {
            let target_addr = match parse_target(&to, port) {
                Ok(a) => a,
                Err(e) => {
                    eprintln!("Error: {e}");
                    std::process::exit(1);
                }
            };
            let specs: Vec<MultipathWorkerSpec> = if bind_paths.is_empty() {
                (0..paths.max(1))
                    .map(|i| MultipathWorkerSpec {
                        path_id: format!("path-{i}"),
                        bind_ip: None,
                        interface_index: None,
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
            };
            match send_multipath(opts).await {
                Ok(r) => {
                    println!(
                        "MULTIPATH SENT {} in {:.3}s blake3={}",
                        format_bytes(r.bytes_sent),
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
    };

    if exit_code != 0 {
        std::process::exit(exit_code);
    }
}
