import { create } from "zustand";

export interface DiscoveredDevice {
  device_id: string;
  display_name: string;
  os: string;
  address: string;
  port: number;
}

interface DeviceStoreState {
  discovered: DiscoveredDevice[];
  addOrUpdate: (device: DiscoveredDevice) => void;
  markUnavailable: (deviceId: string) => void;
}

export const useDeviceStore = create<DeviceStoreState>((set) => ({
  discovered: [],
  addOrUpdate: (device) =>
    set((s) => {
      const exists = s.discovered.some((d) => d.device_id === device.device_id);
      if (exists) {
        return {
          discovered: s.discovered.map((d) =>
            d.device_id === device.device_id ? device : d,
          ),
        };
      }
      return { discovered: [...s.discovered, device] };
    }),
  markUnavailable: (deviceId) =>
    set((s) => ({
      discovered: s.discovered.filter((d) => d.device_id !== deviceId),
    })),
}));
