export type TransferMode = "SmartAuto" | "Turbo" | "Eco" | "Failover" | "Manual";

export interface ApiError {
  code: string;
  message: string;
  recoverable: boolean;
}

export interface AppInfoResponse {
  name: string;
  version: string;
  protocol_version: number;
  default_port: number;
  default_chunk_size_bytes: number;
  small_file_threshold_bytes: number;
  max_batch_payload_bytes: number;
  initial_in_flight_per_path: number;
  global_buffer_budget_bytes: number;
  os_name: string;
  arch: string;
}

export interface PlatformCapabilities {
  os_name: string;
  supports_interface_binding: boolean;
  supports_adapter_enumeration: boolean;
  supports_wifi_scan: boolean;
  supports_metered_detection: boolean;
}

export interface AppSettings {
  device_display_name: string;
  listen_port: number;
  default_mode: TransferMode;
  chunk_size_bytes: number;
  global_buffer_budget_bytes: number;
  visibility_mode: string;
  allow_metered_by_default: boolean;
}

export interface PublicIdentityResponse {
  display_name: string;
  fingerprint_sha256: string | null;
  key_protected_at_rest: boolean;
  identity_initialized: boolean;
  status_note: string;
}

export type AdapterKind =
  | "Ethernet"
  | "WiFi"
  | "UsbTetherOrMobile"
  | "Loopback"
  | "Other";

export type MeteredStatus = "Unmetered" | "Metered" | "Unknown";

export interface NetworkAdapterInfo {
  stable_id: string;
  friendly_name: string;
  description: string;
  interface_index: number;
  kind: AdapterKind;
  is_up: boolean;
  link_speed_bps: number;
  ipv4_addresses: string[];
  ipv6_addresses: string[];
  metered: MeteredStatus;
}

export interface WifiInterfaceInfo {
  description: string;
  state_code: number;
}

export interface WifiNetworkInfo {
  interface_description: string;
  ssid: string;
  signal_quality_pct: number;
  security_enabled: boolean;
  is_connected: boolean;
}

export interface WifiSnapshotResponse {
  interface_count: number;
  interfaces: WifiInterfaceInfo[];
  networks: WifiNetworkInfo[];
  scan_note: string | null;
}

export interface StorageInfoResponse {
  path: string;
  available_bytes: number;
  available_gib: number;
}

export interface TransferSummaryItem {
  transfer_id: string;
  peer_id: string;
  direction: string;
  state: string;
  updated_at_ms: number;
}

export interface NetworkPreferences {
  transfer_mode: TransferMode;
  disabled_adapter_ids: string[];
  manual_selected_adapter_ids: string[];
  consented_metered_adapter_ids: string[];
}

export interface PathDecision {
  path_id: string;
  friendly_name: string;
  eligible: boolean;
  selected: boolean;
  reason: string;
  score: number;
}

export type DesktopEventPayload =
  | { type: "network_adapter_connected"; stable_id: string; friendly_name: string }
  | { type: "network_adapter_disconnected"; stable_id: string; friendly_name: string }
  | {
      type: "device_discovered";
      device_id: string;
      display_name: string;
      os: string;
      address: string;
      port: number;
    }
  | { type: "device_unavailable"; device_id: string }
  | { type: "transfer_started"; transfer_id: string; total_bytes: number }
  | {
      type: "transfer_progress";
      transfer_id: string;
      state: string;
      unique_durable_bytes: number;
      total_bytes: number;
      speed_mib_per_sec: number;
      eta_seconds: number;
    }
  | {
      type: "path_throughput_updated";
      transfer_id: string;
      path_id: string;
      status: string;
      goodput_mib_per_sec: number;
      idle_reason: string | null;
    }
  | {
      type: "chunk_progress_updated";
      transfer_id: string;
      completed_chunks: number;
      total_chunks: number;
    }
  | {
      type: "storage_warning";
      destination_dir: string;
      available_bytes: number;
      required_bytes: number;
    }
  | { type: "transfer_paused"; transfer_id: string; reason: string | null }
  | { type: "transfer_resumed"; transfer_id: string }
  | { type: "transfer_completed"; transfer_id: string; verified_blake3: string | null }
  | { type: "transfer_failed"; transfer_id: string; error_code: string; message: string }
  | {
      type: "recovery_available";
      transfer_id: string;
      state: string;
      completed_chunks: number;
    };
