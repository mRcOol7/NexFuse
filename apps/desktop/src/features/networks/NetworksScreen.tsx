import { RefreshCw, Wifi } from "lucide-react";
import { useNetworkStore } from "@/stores/networkStore";
import { Badge, Button } from "@/components/ui";
import { AlertBanner } from "@/components/feedback/AlertBanner";
import { EmptyState } from "@/components/common/EmptyState";
import { NetworkCard } from "@/components/common/cards";

export function NetworksScreen() {
  const adapters = useNetworkStore((s) => s.adapters);
  const wifi = useNetworkStore((s) => s.wifi);
  const loading = useNetworkStore((s) => s.loading);
  const error = useNetworkStore((s) => s.error);
  const refresh = useNetworkStore((s) => s.refresh);

  return (
    <div className="flex flex-col gap-5">
      <div className="flex items-center justify-between gap-3">
        <div>
          <h2 className="text-[17px] font-semibold text-[var(--nf-text)]">
            Local network connections
          </h2>
          <p className="text-[13px] text-[var(--nf-text-muted)]">
            NexFuse never changes your Wi-Fi or Ethernet settings without asking first.
          </p>
        </div>
        <Button size="sm" onClick={() => void refresh()} disabled={loading}>
          <RefreshCw className="h-3.5 w-3.5" aria-hidden="true" />
          Refresh
        </Button>
      </div>

      {error ? (
        <AlertBanner
          tone="warning"
          title="Network information unavailable"
          description="Open NexFuse as a desktop app to view your Ethernet, Wi-Fi, and USB network connections."
          actionLabel="Retry"
          onAction={() => void refresh()}
        />
      ) : null}

      {adapters.length === 0 ? (
        <EmptyState
          icon={Wifi}
          title="No network adapters detected"
          description="Refresh while running the desktop app to inspect your local Ethernet, Wi-Fi, and USB connections."
        />
      ) : (
        <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
          {adapters.map((adapter) => (
            <NetworkCard
              key={adapter.stable_id}
              name={adapter.friendly_name}
              description={adapter.description}
              kind={adapter.kind}
              isUp={adapter.is_up}
              linkSpeedBps={adapter.link_speed_bps}
              addresses={adapter.ipv4_addresses}
            />
          ))}
        </div>
      )}

      <section className="rounded-[var(--nf-radius-lg)] border border-[var(--nf-border)] bg-[var(--nf-surface)] p-5 shadow-[var(--nf-shadow-xs)]">
        <div className="flex items-center justify-between gap-3">
          <h3 className="text-[16px] font-semibold text-[var(--nf-text)]">
            Wi-Fi networks
          </h3>
          <Badge tone="neutral">
            {wifi ? `${wifi.interface_count} adapter(s)` : "Not scanned"}
          </Badge>
        </div>
        {wifi && wifi.networks.length > 0 ? (
          <ul className="mt-3 divide-y divide-[var(--nf-border-subtle)] text-[14px]">
            {wifi.networks.map((net, i) => (
              <li
                key={`${net.interface_description}-${net.ssid}-${i}`}
                className="flex items-center justify-between py-2.5"
              >
                <span className="font-medium text-[var(--nf-text)]">
                  {net.ssid || "Hidden network"}
                </span>
                <div className="flex items-center gap-2">
                  {net.is_connected ? <Badge tone="success">Connected</Badge> : null}
                  <span className="font-mono-data text-[12px] text-[var(--nf-text-secondary)]">
                    {net.signal_quality_pct}%
                  </span>
                </div>
              </li>
            ))}
          </ul>
        ) : (
          <p className="mt-2 text-[13px] text-[var(--nf-text-secondary)]">
            No nearby Wi-Fi networks are currently listed. Switching networks directly inside NexFuse requires explicit confirmation.
          </p>
        )}
      </section>
    </div>
  );
}
