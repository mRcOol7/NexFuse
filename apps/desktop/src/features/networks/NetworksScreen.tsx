import { RefreshCw, Wifi } from "lucide-react";
import { useNetworkStore } from "@/stores/networkStore";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { ErrorBanner } from "@/components/feedback/ErrorBanner";
import { EmptyState } from "@/components/common/EmptyState";
import { formatLinkSpeed } from "@/utils/format";

export function NetworksScreen() {
  const adapters = useNetworkStore((s) => s.adapters);
  const wifi = useNetworkStore((s) => s.wifi);
  const loading = useNetworkStore((s) => s.loading);
  const error = useNetworkStore((s) => s.error);
  const refresh = useNetworkStore((s) => s.refresh);

  return (
    <div className="flex flex-col gap-5">
      <div className="flex items-center justify-between">
        <div>
          <h2 className="text-sm font-semibold text-[var(--nf-text)]">
            Network Adapters
          </h2>
          <p className="text-xs text-[var(--nf-text-muted)]">
            Read-only enumeration from OS networking APIs. Adapter configuration is never modified automatically.
          </p>
        </div>
        <Button size="sm" onClick={() => void refresh()} disabled={loading}>
          <RefreshCw className="h-3.5 w-3.5" aria-hidden="true" />
          Refresh
        </Button>
      </div>

      {error ? <ErrorBanner error={error} /> : null}

      {adapters.length === 0 ? (
        <EmptyState
          icon={Wifi}
          title="No adapters loaded"
          description="Connect through the Tauri desktop runtime and refresh to enumerate local Ethernet, Wi-Fi, USB tethering, and loopback interfaces."
        />
      ) : (
        <div className="overflow-hidden rounded-[var(--nf-radius-lg)] border border-[var(--nf-border)] bg-[var(--nf-surface)]">
          <table className="w-full text-left text-sm">
            <thead className="border-b border-[var(--nf-border)] bg-[var(--nf-surface-muted)] text-xs text-[var(--nf-text-secondary)]">
              <tr>
                <th className="px-4 py-2.5 font-medium">Adapter</th>
                <th className="px-4 py-2.5 font-medium">Type</th>
                <th className="px-4 py-2.5 font-medium">Status</th>
                <th className="px-4 py-2.5 font-medium">Link Speed</th>
                <th className="px-4 py-2.5 font-medium">Addresses</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-[var(--nf-border-subtle)]">
              {adapters.map((adapter) => (
                <tr key={adapter.stable_id}>
                  <td className="px-4 py-3">
                    <p className="font-medium text-[var(--nf-text)]">
                      {adapter.friendly_name}
                    </p>
                    <p className="text-xs text-[var(--nf-text-muted)]">
                      {adapter.description} (ifIndex {adapter.interface_index})
                    </p>
                  </td>
                  <td className="px-4 py-3 text-xs text-[var(--nf-text-secondary)]">
                    {adapter.kind}
                  </td>
                  <td className="px-4 py-3">
                    <Badge tone={adapter.is_up ? "success" : "neutral"}>
                      {adapter.is_up ? "Up" : "Down"}
                    </Badge>
                  </td>
                  <td className="px-4 py-3 font-mono-data text-xs text-[var(--nf-text-secondary)]">
                    {formatLinkSpeed(adapter.link_speed_bps)}
                  </td>
                  <td className="px-4 py-3 font-mono-data text-xs text-[var(--nf-text-secondary)]">
                    {adapter.ipv4_addresses.length > 0
                      ? adapter.ipv4_addresses.join(", ")
                      : "—"}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}

      <section className="rounded-[var(--nf-radius-lg)] border border-[var(--nf-border)] bg-[var(--nf-surface)] p-5">
        <div className="flex items-center justify-between gap-3">
          <h3 className="text-sm font-semibold text-[var(--nf-text)]">
            Wi-Fi Visibility (Read-Only)
          </h3>
          <Badge tone="neutral">
            {wifi ? `${wifi.interface_count} interface(s)` : "Not queried"}
          </Badge>
        </div>
        {wifi?.scan_note ? (
          <p className="mt-2 text-xs text-[var(--nf-text-muted)]">{wifi.scan_note}</p>
        ) : null}
        {wifi && wifi.networks.length > 0 ? (
          <ul className="mt-3 divide-y divide-[var(--nf-border-subtle)] text-sm">
            {wifi.networks.map((net, i) => (
              <li
                key={`${net.interface_description}-${net.ssid}-${i}`}
                className="flex items-center justify-between py-2"
              >
                <span className="font-medium text-[var(--nf-text)]">
                  {net.ssid || "(Hidden network)"}
                </span>
                <div className="flex items-center gap-2">
                  {net.is_connected ? <Badge tone="success">Connected</Badge> : null}
                  <span className="font-mono-data text-xs text-[var(--nf-text-secondary)]">
                    {net.signal_quality_pct}%
                  </span>
                </div>
              </li>
            ))}
          </ul>
        ) : (
          <p className="mt-2 text-xs text-[var(--nf-text-secondary)]">
            No cached Wi-Fi networks reported. Connect/disconnect controls require explicit consent in Phase 6.2.
          </p>
        )}
      </section>
    </div>
  );
}
