//! Headless NexFuse CLI entry point (Phase 0 scaffold).

use clap::{Parser, Subcommand};
use nexfuse_core::{DEFAULT_CHUNK_SIZE, DEFAULT_PORT, PROTOCOL_VERSION};
use nexfuse_platform::current_platform;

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
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();
    let cli = Cli::parse();
    match cli.command {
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
        }
    }
}
