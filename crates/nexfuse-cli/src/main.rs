//! Headless NexFuse CLI (Phase 1 single-path authenticated TLS transfer engine).

use clap::{Parser, Subcommand};
use nexfuse_core::{
    format_bytes, DEFAULT_CHUNK_SIZE, DEFAULT_PORT, DEFAULT_STORAGE_SAFETY_MARGIN, PROTOCOL_VERSION,
};
use nexfuse_platform::current_platform;
use nexfuse_transfer::single_path::{
    receive_once, send_file, ProgressUpdate, ReceiveOptions, SendOptions,
};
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
    /// Listen for one authenticated TLS transfer into a selected destination directory.
    Receive {
        /// Destination directory where verified files are saved.
        #[arg(long)]
        dest: PathBuf,
        /// Bind IP address (default: 127.0.0.1 for safe local testing; pass LAN IP when ready).
        #[arg(long, default_value = "127.0.0.1")]
        bind: String,
        /// TCP port to listen on (configurable default: 45870).
        #[arg(long, default_value_t = DEFAULT_PORT)]
        port: u16,
        /// Allow overwriting an existing file at the destination.
        #[arg(long, default_value_t = false)]
        overwrite: bool,
        /// Automatically accept the incoming transfer (intended for automated testing only).
        #[arg(long, default_value_t = false, conflicts_with = "auto_reject")]
        auto_accept: bool,
        /// Automatically reject the incoming transfer (intended for automated testing only).
        #[arg(long, default_value_t = false)]
        auto_reject: bool,
        /// Safety headroom reserved on the destination volume in bytes.
        #[arg(long, default_value_t = DEFAULT_STORAGE_SAFETY_MARGIN)]
        safety_margin: u64,
        /// Simulate limited available disk space in bytes (requires `--features test-hooks`).
        #[cfg(feature = "test-hooks")]
        #[arg(long)]
        simulate_available_bytes: Option<u64>,
    },
    /// Send a single file to a receiver using pinned TLS and 4 MiB chunks.
    Send {
        /// Path to the source file to send.
        #[arg(long)]
        file: PathBuf,
        /// Receiver IP address or host:port.
        #[arg(long)]
        to: String,
        /// Receiver port (used when `--to` does not include `:port`).
        #[arg(long, default_value_t = DEFAULT_PORT)]
        port: u16,
        /// Expected SHA-256 certificate fingerprint printed by the receiver.
        #[arg(long)]
        fingerprint: String,
        /// Logical chunk size in bytes (default: 4 MiB, max: 4 MiB).
        #[arg(long, default_value_t = DEFAULT_CHUNK_SIZE)]
        chunk_size: usize,
        /// Flip one byte in this chunk index after hashing (requires `--features test-hooks`).
        #[cfg(feature = "test-hooks")]
        #[arg(long)]
        corrupt_chunk: Option<u64>,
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

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();
    let cli = Cli::parse();

    let exit_code = match cli.command {
        Commands::Info => {
            let caps = current_platform();
            println!(
                "NexFuse v{} (protocol v{}, port {}, chunk {} MiB, os {}, bind={}, wifi_scan={})",
                env!("CARGO_PKG_VERSION"),
                PROTOCOL_VERSION,
                DEFAULT_PORT,
                DEFAULT_CHUNK_SIZE / (1024 * 1024),
                caps.os_name,
                caps.supports_interface_binding,
                caps.supports_wifi_scan,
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
            let res = receive_once(
                opts,
                |bound, fp| {
                    println!("READY {bound}");
                    println!("FINGERPRINT {fp}");
                    let _ = io::stdout().flush();
                },
                |offer| {
                    println!(
                        "Incoming offer from '{}' -> '{}' ({}) [available: {}] blake3={}",
                        offer.peer_name,
                        offer.file_name,
                        format_bytes(offer.size_bytes),
                        format_bytes(offer.available_bytes),
                        offer.expected_blake3
                    );
                    if auto_accept {
                        return true;
                    }
                    if auto_reject {
                        return false;
                    }
                    print!("Accept transfer? [y/N]: ");
                    let _ = io::stdout().flush();
                    let mut line = String::new();
                    if io::stdin().read_line(&mut line).is_ok() {
                        matches!(line.trim().to_ascii_lowercase().as_str(), "y" | "yes")
                    } else {
                        false
                    }
                },
                |p| print_progress("RECV", &p),
            )
            .await;

            match res {
                Ok(report) => {
                    println!(
                        "COMPLETE {} ({}) in {:.3}s blake3={}",
                        report.output_path.display(),
                        format_bytes(report.bytes_received),
                        report.elapsed_secs,
                        report.verified_blake3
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
            let target_str = if to.contains(':') {
                to.clone()
            } else {
                format!("{to}:{port}")
            };
            let target_addr: SocketAddr = match target_str.parse() {
                Ok(a) => a,
                Err(e) => {
                    eprintln!("Error: invalid target address '{target_str}': {e}");
                    std::process::exit(1);
                }
            };
            let host = target_addr.ip().to_string();
            let device_name =
                std::env::var("COMPUTERNAME").unwrap_or_else(|_| "nexfuse-sender".into());
            let opts = SendOptions {
                target_addr,
                server_name: host,
                expected_fingerprint: fingerprint,
                file_path: file,
                device_name,
                chunk_size,
                #[cfg(feature = "test-hooks")]
                corrupt_chunk_index: corrupt_chunk,
            };
            match send_file(opts, |p| print_progress("SEND", &p)).await {
                Ok(report) => {
                    println!(
                        "SENT {} in {:.3}s blake3={}",
                        format_bytes(report.bytes_sent),
                        report.elapsed_secs,
                        report.verified_blake3
                    );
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
