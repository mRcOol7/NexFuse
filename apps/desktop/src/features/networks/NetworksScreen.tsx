import { useEffect, useMemo, useState } from "react";
import { RefreshCw, Wifi } from "lucide-react";
import { useDeviceStore } from "@/stores/deviceStore";
import { useNetworkStore } from "@/stores/networkStore";
import { useToastStore } from "@/stores/toastStore";
import { useTransferStore } from "@/stores/transferStore";
import { nexfuseIpc } from "@/services/ipc/client";
import type { NetworkAdapterInfo, TransferMode, WifiNetworkInfo } from "@/types/ipc";
import { Badge, Button, ConfirmDialog, Switch, Tabs } from "@/components/ui";
import { AlertBanner } from "@/components/feedback/AlertBanner";
import { EmptyState } from "@/components/common/EmptyState";
import { MultipathVisualizer, type MultipathNode } from "@/components/charts";
import { AdapterManagerCard } from "./components/AdapterManagerCard";
import { WifiSection } from "./components/WifiSection";

const MODE_TABS: readonly { id: TransferMode; label: string }[] = [
  { id: "SmartAuto", label: "Smart Auto" },
  { id: "Turbo", label: "Turbo" },
  { id: "Eco", label: "Eco" },
  { id: "Failover", label: "Failover" },
  { id: "Manual", label: "Manual" },
];

function isPhysicalAdapter(adapter: NetworkAdapterInfo): boolean {
  if (adapter.kind === "Loopback") return false;
  const lower = `${adapter.friendly_name} ${adapter.description}`.toLowerCase();
  if (
    lower.includes("virtual") ||
    lower.includes("vmware") ||
    lower.includes("vbox") ||
    lower.includes("hyper-v") ||
    lower.includes("teredo") ||
    lower.includes("isatap") ||
    lower.includes("loopback") ||
    lower.includes("miniport")
  ) {
    return false;
  }
  return true;
}

export function NetworksScreen() {
  const adapters = useNetworkStore((s) => s.adapters);
  const wifi = useNetworkStore((s) => s.wifi);
  const preferences = useNetworkStore((s) => s.preferences);
  const decisions = useNetworkStore((s) => s.decisions);
  const loading = useNetworkStore((s) => s.loading);
  const scanning = useNetworkStore((s) => s.scanning);
  const error = useNetworkStore((s) => s.error);
  const refresh = useNetworkStore((s) => s.refresh);
  const scanWifi = useNetworkStore((s) => s.scanWifi);
  const setTransferMode = useNetworkStore((s) => s.setTransferMode);
  const toggleAdapterAllowed = useNetworkStore((s) => s.toggleAdapterAllowed);
  const toggleManualSelected = useNetworkStore((s) => s.toggleManualSelected);
  const setMeteredConsent = useNetworkStore((s) => s.setMeteredConsent);
  const discovered = useDeviceStore((s) => s.discovered);
  const activeTransfers = useTransferStore((s) => s.active);
  const pushToast = useToastStore((s) => s.push);

  const [showAllAdapters, setShowAllAdapters] = useState(false);
  const [pendingMetered, setPendingMetered] = useState<NetworkAdapterInfo | null>(null);
  const [pendingWifi, setPendingWifi] = useState<WifiNetworkInfo | null>(null);

  // Lightweight live refresh while the Networks screen is open; cleaned up on unmount.
  useEffect(() => {
    const id = window.setInterval(() => {
      void refresh();
    }, 15_000);
    return () => window.clearInterval(id);
  }, [refresh]);

  const visibleAdapters = useMemo(
    () => (showAllAdapters ? adapters : adapters.filter(isPhysicalAdapter)),
    [adapters, showAllAdapters],
  );

  const connectedCount = useMemo(
    () => adapters.filter((a) => isPhysicalAdapter(a) && a.is_up).length,
    [adapters],
  );

  const permittedCount = useMemo(
    () =>
      adapters.filter(
        (a) =>
          isPhysicalAdapter(a) &&
          !preferences.disabled_adapter_ids.includes(a.stable_id),
      ).length,
    [adapters, preferences.disabled_adapter_ids],
  );

  const visualizerPaths: MultipathNode[] = useMemo(() => {
    const peerUp = discovered.length > 0;
    return adapters
      .filter((a) => isPhysicalAdapter(a) && a.is_up)
      .slice(0, 4)
      .map((a) => {
        const disabled = preferences.disabled_adapter_ids.includes(a.stable_id);
        return {
          id: a.stable_id,
          label: a.friendly_name,
          kind:
            a.kind === "WiFi"
              ? "WiFi"
              : a.kind === "UsbTetherOrMobile"
                ? "UsbTether"
                : "Ethernet",
          state: disabled ? "idle" : peerUp ? "selected" : "connected",
        };
      });
  }, [adapters, discovered.length, preferences.disabled_adapter_ids]);

  const currentConnectedSsid = useMemo(
    () => wifi?.networks.find((n) => n.is_connected)?.ssid ?? "Not connected",
    [wifi],
  );

  const handleConfirmWifiSwitch = async () => {
    const target = pendingWifi;
    setPendingWifi(null);
    if (!target) return;
    try {
      await nexfuseIpc.connectWifiNetwork(
        target.interface_description,
        target.ssid,
        true,
      );
      pushToast({
        title: "Wi-Fi switch requested",
        message: `Requested connection to ${target.ssid || "hidden network"}.`,
        tone: "info",
      });
    } catch (err) {
      const msg =
        typeof err === "object" && err !== null && "message" in err
          ? String((err as { message: unknown }).message)
          : "Your current Wi-Fi connection was not changed.";
      pushToast({
        title: "Wi-Fi switch not executed",
        message: msg,
        tone: "warning",
      });
    }
  };

  return (
    <div className="flex flex-col gap-5">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex flex-wrap items-center gap-2">
          <Badge tone={connectedCount > 0 ? "success" : "neutral"}>
            {connectedCount} connected
          </Badge>
          <Badge tone="neutral">{permittedCount} permitted for transfers</Badge>
          <Badge tone="accent">{preferences.transfer_mode}</Badge>
        </div>
        <div className="flex items-center gap-3">
          <label className="inline-flex items-center gap-2 text-[13px] text-[var(--nf-text-secondary)]">
            <Switch
              checked={showAllAdapters}
              onCheckedChange={setShowAllAdapters}
              label="Show loopback and virtual adapters"
            />
            <span>Show all adapters</span>
          </label>
          <Button size="sm" onClick={() => void refresh()} disabled={loading}>
            <RefreshCw className="h-3.5 w-3.5" aria-hidden="true" />
            Refresh
          </Button>
        </div>
      </div>

      {error ? (
        <AlertBanner
          tone="warning"
          title="Network information unavailable"
          description="Open NexFuse as a desktop app to inspect adapters, manage Wi-Fi visibility, and save transfer path preferences."
          actionLabel="Retry"
          onAction={() => void refresh()}
        />
      ) : null}

      <section
        aria-label="Transfer mode selection"
        className="space-y-3 rounded-[var(--nf-radius-lg)] border border-[var(--nf-border)] bg-[var(--nf-surface)] p-5 shadow-[var(--nf-shadow-xs)]"
      >
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div>
            <h2 className="text-[16px] font-semibold text-[var(--nf-text)]">
              Transfer mode
            </h2>
            <p className="text-[12px] text-[var(--nf-text-muted)]">
              Selection rules are enforced by the local NexFuse engine. Disabling a path here never disables your Windows adapter.
            </p>
          </div>
          <Tabs
            label="Transfer mode"
            items={MODE_TABS}
            value={preferences.transfer_mode}
            onChange={(mode) => void setTransferMode(mode)}
          />
        </div>
      </section>

      <MultipathVisualizer
        paths={visualizerPaths}
        peerConnected={discovered.length > 0}
        receiverLabel={discovered[0]?.display_name ?? "No peer connected"}
      />

      <section aria-label="Network adapters" className="space-y-3">
        <h2 className="text-[16px] font-semibold text-[var(--nf-text)]">
          Network adapters
        </h2>
        {visibleAdapters.length === 0 ? (
          <EmptyState
            icon={Wifi}
            title="No network adapters detected"
            description="Open NexFuse as a desktop app and refresh to view Ethernet, Wi-Fi, and USB network connections."
          />
        ) : (
          <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
            {visibleAdapters.map((adapter) => {
              const allowed = !preferences.disabled_adapter_ids.includes(
                adapter.stable_id,
              );
              const decision = decisions.find((d) =>
                d.path_id.endsWith(adapter.friendly_name),
              );
              return (
                <AdapterManagerCard
                  key={adapter.stable_id}
                  adapter={adapter}
                  allowedForTransfers={allowed}
                  manualMode={preferences.transfer_mode === "Manual"}
                  manualSelected={preferences.manual_selected_adapter_ids.includes(
                    adapter.stable_id,
                  )}
                  decision={decision}
                  onToggleAllowed={(next) =>
                    void toggleAdapterAllowed(adapter.stable_id, next)
                  }
                  onToggleManual={(selected) =>
                    void toggleManualSelected(adapter.stable_id, selected)
                  }
                  onRequestMeteredConsent={() => setPendingMetered(adapter)}
                />
              );
            })}
          </div>
        )}
      </section>

      <WifiSection
        wifi={wifi}
        scanning={scanning}
        onScan={() => void scanWifi()}
        onRequestSwitch={(net) => setPendingWifi(net)}
      />

      <ConfirmDialog
        open={Boolean(pendingMetered)}
        title="Allow metered connection?"
        description={
          pendingMetered
            ? `${pendingMetered.friendly_name} is marked as metered. Using it for large file transfers may consume mobile data charges. Allow it for NexFuse transfers?`
            : ""
        }
        confirmLabel="Allow metered path"
        onConfirm={() => {
          if (pendingMetered) {
            void setMeteredConsent(pendingMetered.stable_id, true);
            void toggleAdapterAllowed(pendingMetered.stable_id, true);
          }
          setPendingMetered(null);
        }}
        onCancel={() => setPendingMetered(null)}
      />

      <ConfirmDialog
        open={Boolean(pendingWifi)}
        title="Switch Wi-Fi network?"
        description={
          pendingWifi
            ? `Adapter: ${pendingWifi.interface_description}. Current: ${currentConnectedSsid}. Requested: ${pendingWifi.ssid || "Hidden network"}. Switching may interrupt connectivity${activeTransfers.length > 0 ? ` and pause ${activeTransfers.length} active transfer(s)` : ""}. No passwords are stored by NexFuse.`
            : ""
        }
        confirmLabel="Confirm switch"
        onConfirm={() => void handleConfirmWifiSwitch()}
        onCancel={() => setPendingWifi(null)}
      />
    </div>
  );
}
