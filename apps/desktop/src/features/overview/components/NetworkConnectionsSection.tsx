import { ArrowRight, Cable, Smartphone, Wifi } from "lucide-react";
import { Badge, Button, Skeleton } from "@/components/ui";
import type { NavRouteId } from "@/constants/navigation";
import type { NetworkAdapterInfo } from "@/types/ipc";
import { formatLinkSpeed } from "@/utils/format";

export interface NetworkConnectionsSectionProps {
  adapters: readonly NetworkAdapterInfo[];
  loading: boolean;
  unavailable: boolean;
  onNavigate: (route: NavRouteId) => void;
}

function isConsumerPhysicalAdapter(adapter: NetworkAdapterInfo): boolean {
  if (adapter.kind === "Loopback") return false;
  const lower = `${adapter.friendly_name} ${adapter.description}`.toLowerCase();
  // Keep loopback & irrelevant virtual tunnel adapters in Diagnostics only.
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
  return (
    adapter.kind === "Ethernet" ||
    adapter.kind === "WiFi" ||
    adapter.kind === "UsbTetherOrMobile"
  );
}

export function NetworkConnectionsSection({
  adapters,
  loading,
  unavailable,
  onNavigate,
}: NetworkConnectionsSectionProps) {
  const physical = adapters.filter(isConsumerPhysicalAdapter);

  return (
    <section
      aria-label="Network connections"
      className="flex flex-col gap-3 rounded-[var(--nf-radius-lg)] border border-[var(--nf-border)] bg-[var(--nf-surface)] p-5 shadow-[var(--nf-shadow-xs)]"
    >
      <div className="flex items-center justify-between gap-3">
        <div className="flex items-center gap-2">
          <Wifi className="h-4 w-4 text-[var(--nf-accent-cyan)]" aria-hidden="true" />
          <h2 className="text-[16px] font-semibold text-[var(--nf-text)]">
            Network connections
          </h2>
        </div>
        <Button variant="ghost" size="sm" onClick={() => onNavigate("networks")}>
          Manage networks
          <ArrowRight className="h-3.5 w-3.5" aria-hidden="true" />
        </Button>
      </div>

      {loading ? (
        <div className="space-y-2.5">
          <Skeleton className="h-12 w-full" />
          <Skeleton className="h-12 w-full" />
        </div>
      ) : unavailable ? (
        <p className="text-[13px] text-[var(--nf-text-secondary)]">
          Network connection status is unavailable outside the desktop app.
        </p>
      ) : physical.length === 0 ? (
        <p className="text-[13px] text-[var(--nf-text-secondary)]">
          No Ethernet, Wi-Fi, or USB network adapters are currently connected.
        </p>
      ) : (
        <ul className="divide-y divide-[var(--nf-border-subtle)]">
          {physical.map((adapter) => {
            const Icon =
              adapter.kind === "WiFi"
                ? Wifi
                : adapter.kind === "UsbTetherOrMobile"
                  ? Smartphone
                  : Cable;
            const meteredLabel =
              adapter.metered === "Metered"
                ? "Metered"
                : adapter.metered === "Unmetered"
                  ? "Unmetered"
                  : null;
            return (
              <li
                key={adapter.stable_id}
                className="flex items-center justify-between gap-3 py-2.5"
              >
                <div className="flex min-w-0 items-center gap-3">
                  <div className="flex h-9 w-9 shrink-0 items-center justify-center rounded-[var(--nf-radius-md)] bg-[var(--nf-surface-muted)] text-[var(--nf-text-secondary)]">
                    <Icon className="h-4 w-4" aria-hidden="true" />
                  </div>
                  <div className="min-w-0">
                    <p className="truncate text-[14px] font-medium text-[var(--nf-text)]">
                      {adapter.friendly_name}
                    </p>
                    <p className="truncate text-[12px] text-[var(--nf-text-muted)]">
                      {adapter.is_up
                        ? `Link speed ${formatLinkSpeed(adapter.link_speed_bps)} · not transfer speed`
                        : "Cable or radio inactive"}
                    </p>
                  </div>
                </div>
                <div className="flex shrink-0 items-center gap-1.5">
                  {meteredLabel ? (
                    <Badge tone={adapter.metered === "Metered" ? "warning" : "neutral"}>
                      {meteredLabel}
                    </Badge>
                  ) : null}
                  <Badge tone={adapter.is_up ? "success" : "neutral"}>
                    {adapter.is_up ? "Connected" : "Disconnected"}
                  </Badge>
                </div>
              </li>
            );
          })}
        </ul>
      )}
    </section>
  );
}
