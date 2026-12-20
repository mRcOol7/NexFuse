import { invoke } from "@tauri-apps/api/core";
import type {
  ApiError,
  AppInfoResponse,
  AppSettings,
  NetworkAdapterInfo,
  NetworkPreferences,
  PathDecision,
  PlatformCapabilities,
  PublicIdentityResponse,
  StorageInfoResponse,
  TransferSummaryItem,
  WifiSnapshotResponse,
} from "@/types/ipc";

function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

function normalizeError(err: unknown): ApiError {
  if (typeof err === "object" && err !== null && "code" in err && "message" in err) {
    const candidate = err as Partial<ApiError>;
    return {
      code: String(candidate.code ?? "IPC_ERROR"),
      message: String(candidate.message ?? "Unknown IPC error"),
      recoverable: Boolean(candidate.recoverable),
    };
  }
  return {
    code: "IPC_ERROR",
    message: err instanceof Error ? err.message : String(err),
    recoverable: true,
  };
}

async function safeInvoke<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  if (!isTauriRuntime()) {
    throw {
      code: "RUNTIME_UNAVAILABLE",
      message: `Tauri runtime is not active; cannot call ${command}.`,
      recoverable: true,
    } satisfies ApiError;
  }
  try {
    return await invoke<T>(command, args);
  } catch (err) {
    throw normalizeError(err);
  }
}

export const nexfuseIpc = {
  isAvailable: isTauriRuntime,
  getAppInfo: () => safeInvoke<AppInfoResponse>("get_app_info"),
  getPlatformCapabilities: () => safeInvoke<PlatformCapabilities>("get_platform_capabilities"),
  getAppSettings: () => safeInvoke<AppSettings>("get_app_settings"),
  getPublicIdentity: () => safeInvoke<PublicIdentityResponse>("get_public_identity"),
  listNetworkAdapters: () => safeInvoke<NetworkAdapterInfo[]>("list_network_adapters"),
  getWifiSnapshot: () => safeInvoke<WifiSnapshotResponse>("get_wifi_snapshot"),
  triggerWifiScan: () => safeInvoke<WifiSnapshotResponse>("trigger_wifi_scan"),
  getNetworkPreferences: () => safeInvoke<NetworkPreferences>("get_network_preferences"),
  saveNetworkPreferences: (preferences: NetworkPreferences) =>
    safeInvoke<NetworkPreferences>("save_network_preferences", { preferences }),
  evaluateTransferPaths: () => safeInvoke<PathDecision[]>("evaluate_transfer_paths"),
  connectWifiNetwork: (
    interfaceDescription: string,
    ssid: string,
    explicitConsent: boolean,
  ) =>
    safeInvoke<void>("connect_wifi_network", {
      interfaceDescription,
      ssid,
      explicitConsent,
    }),
  disconnectWifiNetwork: (interfaceDescription: string, explicitConsent: boolean) =>
    safeInvoke<void>("disconnect_wifi_network", {
      interfaceDescription,
      explicitConsent,
    }),
  getAvailableStorage: (path?: string) =>
    safeInvoke<StorageInfoResponse>("get_available_storage", path ? { path } : {}),
  listTransferHistory: () => safeInvoke<TransferSummaryItem[]>("list_transfer_history"),
  getActiveTransferStatus: () => safeInvoke<TransferSummaryItem[]>("get_active_transfer_status"),
};
