import { create } from "zustand";
import type { ApiError, NetworkAdapterInfo, WifiSnapshotResponse } from "@/types/ipc";
import { nexfuseIpc } from "@/services/ipc/client";

interface NetworkStoreState {
  adapters: NetworkAdapterInfo[];
  wifi: WifiSnapshotResponse | null;
  loading: boolean;
  error: ApiError | null;
  refresh: () => Promise<void>;
}

export const useNetworkStore = create<NetworkStoreState>((set) => ({
  adapters: [],
  wifi: null,
  loading: false,
  error: null,
  refresh: async () => {
    set({ loading: true, error: null });
    try {
      const [adapters, wifi] = await Promise.all([
        nexfuseIpc.listNetworkAdapters(),
        nexfuseIpc.getWifiSnapshot(),
      ]);
      set({ adapters, wifi, loading: false });
    } catch (err) {
      set({ loading: false, error: err as ApiError });
    }
  },
}));
