import { ArrowRight, Laptop, Radar } from "lucide-react";
import { Badge, Button } from "@/components/ui";
import type { NavRouteId } from "@/constants/navigation";

export type DiscoveryUiState =
  | "unavailable"
  | "searching"
  | "empty"
  | "discovered"
  | "failed";

export interface DashboardDevice {
  id: string;
  name: string;
  os?: string;
  trusted: boolean;
  reachable: boolean;
  pathsLabel?: string;
}

export interface NearbyDevicesSectionProps {
  state: DiscoveryUiState;
  devices: readonly DashboardDevice[];
  onNavigate: (route: NavRouteId) => void;
}

export function NearbyDevicesSection({
  state,
  devices,
  onNavigate,
}: NearbyDevicesSectionProps) {
  return (
    <section
      aria-label="Nearby devices"
      className="flex flex-col gap-3 rounded-[var(--nf-radius-lg)] border border-[var(--nf-border)] bg-[var(--nf-surface)] p-5 shadow-[var(--nf-shadow-xs)]"
    >
      <div className="flex items-center justify-between gap-3">
        <div className="flex items-center gap-2">
          <Radar className="h-4 w-4 text-[var(--nf-accent)]" aria-hidden="true" />
          <h2 className="text-[16px] font-semibold text-[var(--nf-text)]">
            Nearby devices
          </h2>
        </div>
        <Button variant="ghost" size="sm" onClick={() => onNavigate("devices")}>
          View all devices
          <ArrowRight className="h-3.5 w-3.5" aria-hidden="true" />
        </Button>
      </div>

      {state === "unavailable" ? (
        <p className="text-[13px] text-[var(--nf-text-secondary)]">
          Device discovery is currently unavailable in this view.
        </p>
      ) : state === "searching" ? (
        <p className="text-[13px] text-[var(--nf-text-secondary)]">
          Searching your local network for NexFuse devices…
        </p>
      ) : state === "failed" ? (
        <p className="text-[13px] text-[var(--nf-warning)]">
          Unable to scan for nearby devices right now. Check your local network connection.
        </p>
      ) : state === "empty" || devices.length === 0 ? (
        <p className="text-[13px] text-[var(--nf-text-secondary)]">
          No nearby devices found yet. Open NexFuse on another device on the same network.
        </p>
      ) : (
        <ul className="divide-y divide-[var(--nf-border-subtle)]">
          {devices.slice(0, 4).map((d) => (
            <li
              key={d.id}
              className="flex items-center justify-between gap-3 py-2.5"
            >
              <div className="flex min-w-0 items-center gap-3">
                <div className="flex h-9 w-9 shrink-0 items-center justify-center rounded-[var(--nf-radius-md)] bg-[var(--nf-surface-muted)] text-[var(--nf-text-secondary)]">
                  <Laptop className="h-4 w-4" aria-hidden="true" />
                </div>
                <div className="min-w-0">
                  <p className="truncate text-[14px] font-medium text-[var(--nf-text)]">
                    {d.name}
                  </p>
                  <p className="truncate text-[12px] text-[var(--nf-text-muted)]">
                    {d.os ?? "Operating system unknown"}
                    {d.pathsLabel ? ` · ${d.pathsLabel}` : ""}
                  </p>
                </div>
              </div>
              <div className="flex shrink-0 items-center gap-1.5">
                <Badge tone={d.trusted ? "success" : "neutral"}>
                  {d.trusted ? "Trusted" : "Unpaired"}
                </Badge>
                <Badge tone={d.reachable ? "accent" : "warning"}>
                  {d.reachable ? "Reachable" : "Offline"}
                </Badge>
              </div>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
