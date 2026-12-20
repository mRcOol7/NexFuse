//! Smart Auto & transfer-mode path selection with explicit metered consent and rejection reasons.

use crate::{AdapterKind, MeteredStatus, NetworkAdapterInfo};
use nexfuse_core::TransferMode;
use serde::{Deserialize, Serialize};

/// Candidate path evaluated after adapter discovery and optional reachability probing.
#[derive(Debug, Clone)]
pub struct PathCandidate {
    pub adapter: NetworkAdapterInfo,
    pub reachable: bool,
    pub rtt_ms: f64,
    pub measured_bps: f64,
    /// Stability in `[0.0, 1.0]` where `1.0` means zero observed drops/timeouts.
    pub stability: f64,
    /// Explicit per-session consent required for metered or unknown-cost cellular/tether paths.
    pub allow_metered: bool,
    /// Used when `TransferMode::Manual` is active.
    pub user_selected: bool,
}

/// Decision explaining why a path was selected or rejected.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PathDecision {
    pub path_id: String,
    pub friendly_name: String,
    pub eligible: bool,
    pub selected: bool,
    pub reason: String,
    pub score: f64,
}

/// Heuristic check for whether two adapters may share a local subnet/interface bottleneck.
pub fn likely_shared_bottleneck(a: &NetworkAdapterInfo, b: &NetworkAdapterInfo) -> bool {
    if a.interface_index == b.interface_index {
        return true;
    }
    for ipa in &a.ipv4_addresses {
        for ipb in &b.ipv4_addresses {
            let oa = ipa.octets();
            let ob = ipb.octets();
            if oa[0] == ob[0] && oa[1] == ob[1] && oa[2] == ob[2] {
                return true;
            }
        }
    }
    false
}

/// Evaluates all candidates under `mode`, returning explicit eligibility and rejection reasons.
pub fn select_paths(mode: TransferMode, candidates: &[PathCandidate]) -> Vec<PathDecision> {
    let mut decisions: Vec<PathDecision> = candidates
        .iter()
        .map(|c| {
            let pid = format!(
                "if-{}-{}",
                c.adapter.interface_index, c.adapter.friendly_name
            );
            if !c.adapter.is_up {
                return PathDecision {
                    path_id: pid,
                    friendly_name: c.adapter.friendly_name.clone(),
                    eligible: false,
                    selected: false,
                    reason: "adapter operational status is down".into(),
                    score: 0.0,
                };
            }
            if c.adapter.ipv4_addresses.is_empty() && c.adapter.ipv6_addresses.is_empty() {
                return PathDecision {
                    path_id: pid,
                    friendly_name: c.adapter.friendly_name.clone(),
                    eligible: false,
                    selected: false,
                    reason: "no usable IPv4/IPv6 address".into(),
                    score: 0.0,
                };
            }
            if !c.reachable {
                return PathDecision {
                    path_id: pid,
                    friendly_name: c.adapter.friendly_name.clone(),
                    eligible: false,
                    selected: false,
                    reason: "authenticated peer unreachable on this path".into(),
                    score: 0.0,
                };
            }
            let needs_consent = c.adapter.kind == AdapterKind::UsbTetherOrMobile
                || c.adapter.metered == MeteredStatus::Metered
                || (mode == TransferMode::Eco && c.adapter.metered != MeteredStatus::Unmetered);
            if needs_consent && !c.allow_metered {
                return PathDecision {
                    path_id: pid,
                    friendly_name: c.adapter.friendly_name.clone(),
                    eligible: false,
                    selected: false,
                    reason: "metered or unknown-cost path requires explicit consent".into(),
                    score: 0.0,
                };
            }
            if mode == TransferMode::Manual && !c.user_selected {
                return PathDecision {
                    path_id: pid,
                    friendly_name: c.adapter.friendly_name.clone(),
                    eligible: true,
                    selected: false,
                    reason: "not selected in Manual mode".into(),
                    score: 0.0,
                };
            }

            let speed_mbps = (c.measured_bps / 1_000_000.0).max(0.1);
            let latency_penalty = 1.0 + (c.rtt_ms.max(0.0) / 100.0);
            let score = (speed_mbps * c.stability.clamp(0.05, 1.0)) / latency_penalty;
            PathDecision {
                path_id: pid,
                friendly_name: c.adapter.friendly_name.clone(),
                eligible: true,
                selected: true,
                reason: "eligible".into(),
                score,
            }
        })
        .collect();

    // In Failover mode, keep only the highest-scoring eligible path selected initially.
    if mode == TransferMode::Failover {
        if let Some((best_idx, _)) = decisions
            .iter()
            .enumerate()
            .filter(|(_, d)| d.eligible)
            .max_by(|a, b| a.1.score.total_cmp(&b.1.score))
        {
            for (i, d) in decisions.iter_mut().enumerate() {
                if d.eligible && i != best_idx {
                    d.selected = false;
                    d.reason = "standby failover path".into();
                }
            }
        }
    }

    decisions
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::Ipv4Addr;

    fn mk_adapter(
        idx: u32,
        name: &str,
        kind: AdapterKind,
        up: bool,
        ip: Ipv4Addr,
        metered: MeteredStatus,
    ) -> NetworkAdapterInfo {
        NetworkAdapterInfo {
            stable_id: format!("id-{idx}"),
            friendly_name: name.into(),
            description: name.into(),
            interface_index: idx,
            kind,
            is_up: up,
            link_speed_bps: 100_000_000,
            ipv4_addresses: vec![ip],
            ipv6_addresses: vec![],
            metered,
        }
    }

    #[test]
    fn denies_metered_tether_without_explicit_consent() {
        let c = PathCandidate {
            adapter: mk_adapter(
                5,
                "USB Tether",
                AdapterKind::UsbTetherOrMobile,
                true,
                Ipv4Addr::new(192, 168, 42, 10),
                MeteredStatus::Metered,
            ),
            reachable: true,
            rtt_ms: 20.0,
            measured_bps: 20_000_000.0,
            stability: 0.9,
            allow_metered: false,
            user_selected: true,
        };
        let d = select_paths(TransferMode::SmartAuto, &[c]);
        assert!(!d[0].eligible);
        assert!(d[0].reason.contains("consent"));
    }

    #[test]
    fn failover_selects_best_single_path_and_keeps_backup_standby() {
        let eth = PathCandidate {
            adapter: mk_adapter(
                2,
                "Ethernet",
                AdapterKind::Ethernet,
                true,
                Ipv4Addr::new(192, 168, 10, 1),
                MeteredStatus::Unmetered,
            ),
            reachable: true,
            rtt_ms: 1.0,
            measured_bps: 100_000_000.0,
            stability: 1.0,
            allow_metered: false,
            user_selected: false,
        };
        let wifi = PathCandidate {
            adapter: mk_adapter(
                18,
                "Wi-Fi",
                AdapterKind::WiFi,
                true,
                Ipv4Addr::new(192, 168, 1, 20),
                MeteredStatus::Unmetered,
            ),
            reachable: true,
            rtt_ms: 8.0,
            measured_bps: 40_000_000.0,
            stability: 0.95,
            allow_metered: false,
            user_selected: false,
        };
        let d = select_paths(TransferMode::Failover, &[eth, wifi]);
        assert!(d[0].selected);
        assert!(!d[1].selected);
        assert!(d[1].reason.contains("standby"));
    }

    #[test]
    fn detects_same_subnet_shared_bottleneck() {
        let a = mk_adapter(
            2,
            "Eth",
            AdapterKind::Ethernet,
            true,
            Ipv4Addr::new(192, 168, 1, 10),
            MeteredStatus::Unmetered,
        );
        let b = mk_adapter(
            18,
            "Wi-Fi",
            AdapterKind::WiFi,
            true,
            Ipv4Addr::new(192, 168, 1, 11),
            MeteredStatus::Unmetered,
        );
        let c = mk_adapter(
            20,
            "Direct",
            AdapterKind::Ethernet,
            true,
            Ipv4Addr::new(192, 168, 10, 1),
            MeteredStatus::Unmetered,
        );
        assert!(likely_shared_bottleneck(&a, &b));
        assert!(!likely_shared_bottleneck(&a, &c));
    }
}
