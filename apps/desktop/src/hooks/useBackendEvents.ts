import { useEffect } from "react";
import { subscribeBackendEvents } from "@/services/events/listener";
import { useDeviceStore } from "@/stores/deviceStore";
import { useNetworkStore } from "@/stores/networkStore";
import { useTransferStore } from "@/stores/transferStore";

/**
 * Registers typed backend event listeners once at the application root and
 * cleans them up deterministically on unmount.
 */
export function useBackendEvents(): void {
  const refreshNetworks = useNetworkStore((s) => s.refresh);
  const refreshTransfers = useTransferStore((s) => s.refresh);
  const addOrUpdateDevice = useDeviceStore((s) => s.addOrUpdate);
  const markDeviceUnavailable = useDeviceStore((s) => s.markUnavailable);

  useEffect(() => {
    let active = true;
    let unlisten: (() => void) | null = null;

    void subscribeBackendEvents((event) => {
      if (!active) return;
      switch (event.type) {
        case "network_adapter_connected":
        case "network_adapter_disconnected":
          void refreshNetworks();
          break;
        case "device_discovered":
          addOrUpdateDevice({
            device_id: event.device_id,
            display_name: event.display_name,
            os: event.os,
            address: event.address,
            port: event.port,
          });
          break;
        case "device_unavailable":
          markDeviceUnavailable(event.device_id);
          break;
        case "transfer_started":
        case "transfer_paused":
        case "transfer_resumed":
        case "transfer_completed":
        case "transfer_failed":
        case "recovery_available":
          void refreshTransfers();
          break;
        default:
          break;
      }
    }).then((fn) => {
      if (!active) {
        fn();
      } else {
        unlisten = fn;
      }
    });

    return () => {
      active = false;
      if (unlisten) unlisten();
    };
  }, [addOrUpdateDevice, markDeviceUnavailable, refreshNetworks, refreshTransfers]);
}
