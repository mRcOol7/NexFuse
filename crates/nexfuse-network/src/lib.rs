//! Adapter enumeration, change monitoring, interface-bound sockets, Smart Auto selector, and metrics.

pub mod selector;

use nexfuse_core::NexFuseError;
pub use nexfuse_platform::{
    create_bound_tcp_socket, current_platform, enumerate_adapters, AdapterKind, MeteredStatus,
    NetworkAdapterInfo, PlatformCapabilities,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::time::{Duration, Instant};
use tokio::net::TcpStream;

/// Adapter state change event emitted when comparing two snapshots.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AdapterChange {
    Added(String),
    Removed(String),
    LinkStateChanged { stable_id: String, is_up: bool },
    AddressChanged(String),
}

/// Computes adapter changes between two enumeration snapshots.
pub fn diff_adapters(
    prev: &[NetworkAdapterInfo],
    curr: &[NetworkAdapterInfo],
) -> Vec<AdapterChange> {
    let prev_map: HashMap<&str, &NetworkAdapterInfo> =
        prev.iter().map(|a| (a.stable_id.as_str(), a)).collect();
    let curr_map: HashMap<&str, &NetworkAdapterInfo> =
        curr.iter().map(|a| (a.stable_id.as_str(), a)).collect();
    let mut changes = Vec::new();
    for (id, a) in &curr_map {
        match prev_map.get(id) {
            None => changes.push(AdapterChange::Added((*id).to_string())),
            Some(old) => {
                if old.is_up != a.is_up {
                    changes.push(AdapterChange::LinkStateChanged {
                        stable_id: (*id).to_string(),
                        is_up: a.is_up,
                    });
                }
                if old.ipv4_addresses != a.ipv4_addresses || old.ipv6_addresses != a.ipv6_addresses
                {
                    changes.push(AdapterChange::AddressChanged((*id).to_string()));
                }
            }
        }
    }
    for id in prev_map.keys() {
        if !curr_map.contains_key(id) {
            changes.push(AdapterChange::Removed((*id).to_string()));
        }
    }
    changes
}

/// Per-interface runtime transfer statistics.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct InterfaceMetrics {
    pub path_id: String,
    pub local_addr: Option<String>,
    pub remote_addr: Option<String>,
    pub interface_index: Option<u32>,
    pub bytes_transferred: u64,
    pub chunks_completed: u64,
    pub failures: u64,
    pub elapsed_ms: u64,
}

impl InterfaceMetrics {
    pub fn goodput_mib_per_sec(&self) -> f64 {
        if self.elapsed_ms == 0 {
            return 0.0;
        }
        (self.bytes_transferred as f64 / (1024.0 * 1024.0)) / (self.elapsed_ms as f64 / 1000.0)
    }
}

/// Performs an interface-bound TCP reachability probe returning RTT in milliseconds.
pub async fn probe_tcp_reachability(
    local_ip: IpAddr,
    if_index: Option<u32>,
    target: SocketAddr,
    timeout: Duration,
) -> Result<f64, NexFuseError> {
    let std_sock = create_bound_tcp_socket(local_ip, if_index)?;
    let sock = tokio::net::TcpSocket::from_std_stream(std_sock.into());
    let start = Instant::now();
    let stream: TcpStream = tokio::time::timeout(timeout, sock.connect(target))
        .await
        .map_err(|_| NexFuseError::Protocol("reachability probe timed out".into()))??;
    drop(stream);
    Ok(start.elapsed().as_secs_f64() * 1000.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diff_detects_added_removed_and_link_change() {
        let a1 = NetworkAdapterInfo {
            stable_id: "id-1".into(),
            friendly_name: "Wi-Fi".into(),
            description: "Wi-Fi".into(),
            interface_index: 1,
            kind: AdapterKind::WiFi,
            is_up: true,
            link_speed_bps: 100,
            ipv4_addresses: vec![],
            ipv6_addresses: vec![],
            metered: MeteredStatus::Unknown,
        };
        let mut a1_down = a1.clone();
        a1_down.is_up = false;
        let a2 = NetworkAdapterInfo {
            stable_id: "id-2".into(),
            ..a1.clone()
        };
        let changes = diff_adapters(&[a1], &[a1_down, a2]);
        assert!(changes.contains(&AdapterChange::Added("id-2".into())));
        assert!(changes.contains(&AdapterChange::LinkStateChanged {
            stable_id: "id-1".into(),
            is_up: false,
        }));
    }
}
