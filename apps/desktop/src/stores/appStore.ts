import { create } from "zustand";
import type { NavRouteId } from "@/constants/navigation";
import type {
  ApiError,
  AppInfoResponse,
  PlatformCapabilities,
  PublicIdentityResponse,
  StorageInfoResponse,
} from "@/types/ipc";
import { nexfuseIpc } from "@/services/ipc/client";

interface AppStoreState {
  activeRoute: NavRouteId;
  sidebarCollapsed: boolean;
  appInfo: AppInfoResponse | null;
  capabilities: PlatformCapabilities | null;
  identity: PublicIdentityResponse | null;
  storage: StorageInfoResponse | null;
  loading: boolean;
  lastError: ApiError | null;
  setActiveRoute: (route: NavRouteId) => void;
  toggleSidebar: () => void;
  loadOverview: () => Promise<void>;
}

export const useAppStore = create<AppStoreState>((set) => ({
  activeRoute: "overview",
  sidebarCollapsed: false,
  appInfo: null,
  capabilities: null,
  identity: null,
  storage: null,
  loading: false,
  lastError: null,
  setActiveRoute: (activeRoute) => set({ activeRoute }),
  toggleSidebar: () => set((s) => ({ sidebarCollapsed: !s.sidebarCollapsed })),
  loadOverview: async () => {
    set({ loading: true, lastError: null });
    try {
      const [appInfo, capabilities, identity, storage] = await Promise.all([
        nexfuseIpc.getAppInfo(),
        nexfuseIpc.getPlatformCapabilities(),
        nexfuseIpc.getPublicIdentity(),
        nexfuseIpc.getAvailableStorage(),
      ]);
      set({ appInfo, capabilities, identity, storage, loading: false });
    } catch (err) {
      set({
        loading: false,
        lastError: err as ApiError,
      });
    }
  },
}));
