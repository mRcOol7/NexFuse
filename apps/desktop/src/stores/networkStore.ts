import { create } from "zustand";
import type {
  ApiError,
  NetworkAdapterInfo,
  NetworkPreferences,
  PathDecision,
  TransferMode,
  WifiSnapshotResponse,
} from "@/types/ipc";
import { nexfuseIpc } from "@/services/ipc/client";

const DEFAULT_PREFS: NetworkPreferences = {
  transfer_mode: "SmartAuto",
  disabled_adapter_ids: [],
  manual_selected_adapter_ids: [],
  consented_metered_adapter_ids: [],
};

interface NetworkStoreState {
  adapters: NetworkAdapterInfo[];
  wifi: WifiSnapshotResponse | null;
  preferences: NetworkPreferences;
  decisions: PathDecision[];
  loading: boolean;
  scanning: boolean;
  error: ApiError | null;
  refresh: () => Promise<void>;
  scanWifi: () => Promise<void>;
  setTransferMode: (mode: TransferMode) => Promise<void>;
  toggleAdapterAllowed: (stableId: string, allow: boolean) => Promise<void>;
  toggleManualSelected: (stableId: string, selected: boolean) => Promise<void>;
  setMeteredConsent: (stableId: string, consented: boolean) => Promise<void>;
}

export const useNetworkStore = create<NetworkStoreState>((set, get) => ({
  adapters: [],
  wifi: null,
  preferences: DEFAULT_PREFS,
  decisions: [],
  loading: false,
  scanning: false,
  error: null,
  refresh: async () => {
    set({ loading: true, error: null });
    try {
      const [adapters, wifi, preferences, decisions] = await Promise.all([
        nexfuseIpc.listNetworkAdapters(),
        nexfuseIpc.getWifiSnapshot(),
        nexfuseIpc.getNetworkPreferences().catch(() => get().preferences),
        nexfuseIpc.evaluateTransferPaths().catch(() => []),
      ]);
      set({ adapters, wifi, preferences, decisions, loading: false });
    } catch (err) {
      set({ loading: false, error: err as ApiError });
    }
  },
  scanWifi: async () => {
    set({ scanning: true });
    try {
      const wifi = await nexfuseIpc.triggerWifiScan();
      set({ wifi, scanning: false });
    } catch {
      set({ scanning: false });
    }
  },
  setTransferMode: async (mode) => {
    const next: NetworkPreferences = { ...get().preferences, transfer_mode: mode };
    set({ preferences: next });
    try {
      await nexfuseIpc.saveNetworkPreferences(next);
      const decisions = await nexfuseIpc.evaluateTransferPaths();
      set({ decisions });
    } catch {
      // Keep local selection visible; backend error stays isolated to desktop runtime checks.
    }
  },
  toggleAdapterAllowed: async (stableId, allow) => {
    const curr = get().preferences.disabled_adapter_ids;
    const disabled_adapter_ids = allow
      ? curr.filter((id) => id !== stableId)
      : Array.from(new Set([...curr, stableId]));
    const next: NetworkPreferences = { ...get().preferences, disabled_adapter_ids };
    set({ preferences: next });
    try {
      await nexfuseIpc.saveNetworkPreferences(next);
      const decisions = await nexfuseIpc.evaluateTransferPaths();
      set({ decisions });
    } catch {
      // Ignore outside Tauri runtime.
    }
  },
  toggleManualSelected: async (stableId, selected) => {
    const curr = get().preferences.manual_selected_adapter_ids;
    const manual_selected_adapter_ids = selected
      ? Array.from(new Set([...curr, stableId]))
      : curr.filter((id) => id !== stableId);
    const next: NetworkPreferences = {
      ...get().preferences,
      manual_selected_adapter_ids,
    };
    set({ preferences: next });
    try {
      await nexfuseIpc.saveNetworkPreferences(next);
      const decisions = await nexfuseIpc.evaluateTransferPaths();
      set({ decisions });
    } catch {
      // Ignore outside Tauri runtime.
    }
  },
  setMeteredConsent: async (stableId, consented) => {
    const curr = get().preferences.consented_metered_adapter_ids;
    const consented_metered_adapter_ids = consented
      ? Array.from(new Set([...curr, stableId]))
      : curr.filter((id) => id !== stableId);
    const next: NetworkPreferences = {
      ...get().preferences,
      consented_metered_adapter_ids,
    };
    set({ preferences: next });
    try {
      await nexfuseIpc.saveNetworkPreferences(next);
      const decisions = await nexfuseIpc.evaluateTransferPaths();
      set({ decisions });
    } catch {
      // Ignore outside Tauri runtime.
    }
  },
}));
