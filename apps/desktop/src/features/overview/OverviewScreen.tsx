import { useMemo } from "react";
import { useAppStore } from "@/stores/appStore";
import { useDeviceStore } from "@/stores/deviceStore";
import { useNetworkStore } from "@/stores/networkStore";
import { useTransferStore } from "@/stores/transferStore";
import { AlertBanner } from "@/components/feedback/AlertBanner";
import { MultipathVisualizer, type MultipathNode } from "@/components/charts";
import { QuickActions } from "./components/QuickActions";
import {
  ActiveTransfersSection,
  type DashboardActiveTransfer,
} from "./components/ActiveTransfersSection";
import { NearbyDevicesSection } from "./components/NearbyDevicesSection";
import { NetworkConnectionsSection } from "./components/NetworkConnectionsSection";
import { RecentTransfersSection } from "./components/RecentTransfersSection";
import { DestinationStorageCard } from "./components/DestinationStorageCard";

export function OverviewScreen() {
  const setActiveRoute = useAppStore((s) => s.setActiveRoute);
  const storage = useAppStore((s) => s.storage);
  const lastError = useAppStore((s) => s.lastError);
  const loadOverview = useAppStore((s) => s.loadOverview);
  const adapters = useNetworkStore((s) => s.adapters);
  const netLoading = useNetworkStore((s) => s.loading);
  const netError = useNetworkStore((s) => s.error);
  const refreshNetworks = useNetworkStore((s) => s.refresh);
  const discovered = useDeviceStore((s) => s.discovered);
  const activeRows = useTransferStore((s) => s.active);
  const historyRows = useTransferStore((s) => s.history);
  const transferError = useTransferStore((s) => s.error);
  const refreshTransfers = useTransferStore((s) => s.refresh);

  const backendUnavailable = Boolean(lastError || netError);

  const activeTransfers: DashboardActiveTransfer[] = useMemo(
    () =>
      activeRows.map((row) => ({
        id: row.transfer_id,
        name: row.transfer_id,
        direction: row.direction,
        peerLabel: row.peer_id,
        state: row.state,
        updatedAtMs: row.updated_at_ms,
      })),
    [activeRows],
  );

  const standbyPaths: MultipathNode[] = useMemo(() => {
    return adapters
      .filter(
        (a) =>
          a.is_up &&
          (a.kind === "Ethernet" ||
            a.kind === "WiFi" ||
            a.kind === "UsbTetherOrMobile"),
      )
      .slice(0, 4)
      .map((a) => ({
        id: a.stable_id,
        label: a.friendly_name,
        kind:
          a.kind === "WiFi"
            ? "WiFi"
            : a.kind === "UsbTetherOrMobile"
              ? "UsbTether"
              : "Ethernet",
        state: "connected",
      }));
  }, [adapters]);

  const discoveryState = backendUnavailable
    ? "unavailable"
    : discovered.length > 0
      ? "discovered"
      : "empty";

  const handleRetry = () => {
    void loadOverview();
    void refreshNetworks();
    void refreshTransfers();
  };

  return (
    <div className="flex flex-col gap-5">
      {backendUnavailable ? (
        <AlertBanner
          tone="warning"
          title="Desktop service unavailable"
          description="Open NexFuse as a desktop app to view live network connections, storage, and transfer history."
          actionLabel="Retry"
          onAction={handleRetry}
        />
      ) : null}

      <QuickActions onNavigate={setActiveRoute} />

      <ActiveTransfersSection
        transfers={activeTransfers}
        onNavigate={setActiveRoute}
      />

      {activeTransfers.length === 0 ? (
        <MultipathVisualizer
          paths={standbyPaths}
          peerConnected={discovered.length > 0}
          receiverLabel={discovered[0]?.display_name ?? "No peer connected"}
        />
      ) : null}

      <div className="grid grid-cols-1 gap-5 lg:grid-cols-2">
        <NearbyDevicesSection
          state={discoveryState}
          devices={discovered.map((d) => ({
            id: d.device_id,
            name: d.display_name,
            os: d.os,
            trusted: false,
            reachable: true,
            pathsLabel: `${d.address}:${d.port}`,
          }))}
          onNavigate={setActiveRoute}
        />

        <NetworkConnectionsSection
          adapters={adapters}
          loading={netLoading}
          unavailable={Boolean(netError)}
          onNavigate={setActiveRoute}
        />
      </div>

      <div className="grid grid-cols-1 gap-5 lg:grid-cols-2">
        <RecentTransfersSection
          items={historyRows}
          unavailable={Boolean(transferError)}
          onNavigate={setActiveRoute}
        />

        <DestinationStorageCard
          configuredDestination={null}
          availableBytes={storage?.available_bytes ?? null}
          unavailable={Boolean(lastError)}
          onNavigate={setActiveRoute}
        />
      </div>
    </div>
  );
}
