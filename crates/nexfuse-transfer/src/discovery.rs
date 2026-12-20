//! Local LAN peer discovery (untrusted hints only; zero secrets advertised).
//! Uses bounded UDP multicast (`239.255.77.70:45871`) with stale-entry expiry,
//! identity deduplication, and `Everyone` / `Trusted` / `Invisible` visibility modes.

use nexfuse_core::{NexFuseError, DEFAULT_PORT, PROTOCOL_VERSION};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::net::{Ipv4Addr, SocketAddr};
use std::time::{Duration, Instant};
use tokio::net::UdpSocket;

/// Multicast group and port reserved for NexFuse local discovery beacons.
pub const DISCOVERY_MULTICAST_ADDR: Ipv4Addr = Ipv4Addr::new(239, 255, 77, 70);
pub const DISCOVERY_PORT: u16 = 45871;
pub const MAX_BEACON_BYTES: usize = 2048;

/// Discovery visibility policy (`DP-08`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum VisibilityMode {
    #[default]
    Everyone,
    Trusted,
    Invisible,
}

impl VisibilityMode {
    pub fn parse(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "everyone" => Some(Self::Everyone),
            "trusted" => Some(Self::Trusted),
            "invisible" => Some(Self::Invisible),
            _ => None,
        }
    }
}

/// Untrusted discovery announcement payload.
/// Never contains private keys, passwords, file lists, or session tokens.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoveryBeacon {
    pub protocol_version: u16,
    pub device_id: String,
    pub display_name: String,
    pub os: String,
    pub transfer_port: u16,
    pub fingerprint_hint: String,
}

/// Cached nearby peer entry with last-seen monotonic instant for expiry.
#[derive(Debug, Clone)]
pub struct DiscoveredPeer {
    pub beacon: DiscoveryBeacon,
    pub source_addr: SocketAddr,
    pub last_seen: Instant,
}

/// Deduplicated, TTL-expiring cache of discovered peers (keyed by `device_id`).
pub struct PeerCache {
    ttl: Duration,
    peers: HashMap<String, DiscoveredPeer>,
}

impl PeerCache {
    pub fn new(ttl: Duration) -> Self {
        Self {
            ttl,
            peers: HashMap::new(),
        }
    }

    /// Inserts or refreshes a peer hint (untrusted until TLS/SAS pairing verifies identity).
    pub fn upsert(&mut self, beacon: DiscoveryBeacon, source_addr: SocketAddr, now: Instant) {
        if beacon.protocol_version != PROTOCOL_VERSION || beacon.device_id.is_empty() {
            return;
        }
        self.peers.insert(
            beacon.device_id.clone(),
            DiscoveredPeer {
                beacon,
                source_addr,
                last_seen: now,
            },
        );
    }

    /// Removes entries older than `self.ttl`.
    pub fn expire(&mut self, now: Instant) -> usize {
        let before = self.peers.len();
        self.peers
            .retain(|_, p| now.saturating_duration_since(p.last_seen) < self.ttl);
        before - self.peers.len()
    }

    pub fn list(&self) -> Vec<&DiscoveredPeer> {
        self.peers.values().collect()
    }
}

/// Broadcasts one discovery beacon (no-op if `visibility == VisibilityMode::Invisible`).
pub async fn send_discovery_beacon(
    beacon: &DiscoveryBeacon,
    visibility: VisibilityMode,
) -> Result<(), NexFuseError> {
    if visibility == VisibilityMode::Invisible {
        return Ok(());
    }
    let payload = serde_json::to_vec(beacon)
        .map_err(|e| NexFuseError::Protocol(format!("serialize beacon: {e}")))?;
    if payload.len() > MAX_BEACON_BYTES {
        return Err(NexFuseError::Protocol(
            "beacon exceeds MAX_BEACON_BYTES".into(),
        ));
    }
    let sock = UdpSocket::bind("0.0.0.0:0").await?;
    let target = SocketAddr::from((DISCOVERY_MULTICAST_ADDR, DISCOVERY_PORT));
    let _ = sock.send_to(&payload, target).await?;
    Ok(())
}

/// Listens for local UDP multicast discovery beacons up to `timeout`.
/// Gracefully handles firewall/multicast restrictions by returning discovered peers so far.
pub async fn discover_peers(timeout: Duration) -> Result<Vec<DiscoveredPeer>, NexFuseError> {
    let sock = match UdpSocket::bind(("0.0.0.0", DISCOVERY_PORT)).await {
        Ok(s) => s,
        Err(_) => return Ok(Vec::new()),
    };
    let _ = sock.join_multicast_v4(DISCOVERY_MULTICAST_ADDR, Ipv4Addr::UNSPECIFIED);

    let mut cache = PeerCache::new(Duration::from_secs(30));
    let mut buf = vec![0u8; MAX_BEACON_BYTES];
    let deadline = Instant::now() + timeout;

    loop {
        let rem = deadline.saturating_duration_since(Instant::now());
        if rem.is_zero() {
            break;
        }
        match tokio::time::timeout(rem, sock.recv_from(&mut buf)).await {
            Ok(Ok((n, src))) => {
                if let Ok(beacon) = serde_json::from_slice::<DiscoveryBeacon>(&buf[..n]) {
                    cache.upsert(beacon, src, Instant::now());
                }
            }
            Ok(Err(_)) | Err(_) => break,
        }
    }
    Ok(cache.list().into_iter().cloned().collect())
}

/// Helper building a beacon with safe non-secret metadata only.
pub fn build_local_beacon(
    device_id: String,
    display_name: String,
    fingerprint_hint: String,
) -> DiscoveryBeacon {
    DiscoveryBeacon {
        protocol_version: PROTOCOL_VERSION,
        device_id,
        display_name,
        os: std::env::consts::OS.to_string(),
        transfer_port: DEFAULT_PORT,
        fingerprint_hint,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn peer_cache_deduplicates_and_expires() {
        let mut cache = PeerCache::new(Duration::from_secs(10));
        let t0 = Instant::now();
        let b1 = build_local_beacon("dev-1".into(), "Laptop A".into(), "aaaa".into());
        cache.upsert(b1.clone(), "192.168.1.10:45871".parse().unwrap(), t0);
        // Same device_id from second interface deduplicates cleanly.
        cache.upsert(b1, "192.168.10.1:45871".parse().unwrap(), t0);
        assert_eq!(cache.list().len(), 1);
        // Wrong protocol version ignored.
        let bad = DiscoveryBeacon {
            protocol_version: 99,
            device_id: "bad".into(),
            display_name: "Evil".into(),
            os: "x".into(),
            transfer_port: 1,
            fingerprint_hint: "0".into(),
        };
        cache.upsert(bad, "10.0.0.1:1".parse().unwrap(), t0);
        assert_eq!(cache.list().len(), 1);
        // Expire after TTL.
        assert_eq!(cache.expire(t0 + Duration::from_secs(11)), 1);
        assert!(cache.list().is_empty());
    }
}
