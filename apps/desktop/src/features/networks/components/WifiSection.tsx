import { Lock, LockOpen, RefreshCw, Wifi } from "lucide-react";
import { Badge, Button } from "@/components/ui";
import { AlertBanner } from "@/components/feedback/AlertBanner";
import type { WifiNetworkInfo, WifiSnapshotResponse } from "@/types/ipc";

export interface WifiSectionProps {
  wifi: WifiSnapshotResponse | null;
  scanning: boolean;
  onScan: () => void;
  onRequestSwitch: (network: WifiNetworkInfo) => void;
}

export function WifiSection({
  wifi,
  scanning,
  onScan,
  onRequestSwitch,
}: WifiSectionProps) {
  const radioCount = wifi?.interface_count ?? 0;

  return (
    <section
      aria-label="Available Wi-Fi networks"
      className="space-y-4 rounded-[var(--nf-radius-lg)] border border-[var(--nf-border)] bg-[var(--nf-surface)] p-5 shadow-[var(--nf-shadow-xs)]"
    >
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-[16px] font-semibold text-[var(--nf-text)]">
            Available Wi-Fi networks
          </h2>
          <p className="text-[12px] text-[var(--nf-text-muted)]">
            {radioCount === 0
              ? "No Wi-Fi adapter reported"
              : `${radioCount} independent Wi-Fi adapter${radioCount > 1 ? "s" : ""} detected`}
          </p>
        </div>
        <Button size="sm" onClick={onScan} disabled={scanning}>
          <RefreshCw className={scanning ? "h-3.5 w-3.5 animate-spin" : "h-3.5 w-3.5"} aria-hidden="true" />
          {scanning ? "Scanning…" : "Scan Wi-Fi"}
        </Button>
      </div>

      {radioCount === 1 ? (
        <AlertBanner
          tone="warning"
          title="Single Wi-Fi adapter detected"
          description="One physical Wi-Fi radio can connect to only one network at a time. Switching networks may disconnect your current Wi-Fi. For simultaneous links, add Ethernet, a USB Wi-Fi adapter, or USB tethering."
        />
      ) : null}

      {wifi?.scan_note ? (
        <p className="text-[12px] text-[var(--nf-text-muted)]">{wifi.scan_note}</p>
      ) : null}

      {wifi && wifi.networks.length > 0 ? (
        <ul className="divide-y divide-[var(--nf-border-subtle)]">
          {wifi.networks.map((net, i) => (
            <li
              key={`${net.interface_description}-${net.ssid}-${i}`}
              className="flex flex-wrap items-center justify-between gap-3 py-2.5"
            >
              <div className="flex min-w-0 items-center gap-3">
                <Wifi className="h-4 w-4 shrink-0 text-[var(--nf-accent-cyan)]" aria-hidden="true" />
                <div className="min-w-0">
                  <p className="truncate text-[14px] font-medium text-[var(--nf-text)]">
                    {net.ssid || "Hidden network"}
                  </p>
                  <p className="truncate text-[12px] text-[var(--nf-text-muted)]">
                    {net.interface_description} · Signal {net.signal_quality_pct}%
                  </p>
                </div>
              </div>
              <div className="flex shrink-0 items-center gap-2">
                {net.security_enabled ? (
                  <Badge tone="neutral">
                    <Lock className="h-3 w-3" aria-hidden="true" />
                    Secured
                  </Badge>
                ) : (
                  <Badge tone="warning">
                    <LockOpen className="h-3 w-3" aria-hidden="true" />
                    Open
                  </Badge>
                )}
                {net.is_connected ? (
                  <Badge tone="success">Connected</Badge>
                ) : (
                  <Button
                    size="sm"
                    variant="secondary"
                    onClick={() => onRequestSwitch(net)}
                  >
                    Switch
                  </Button>
                )}
              </div>
            </li>
          ))}
        </ul>
      ) : (
        <p className="text-[13px] text-[var(--nf-text-secondary)]">
          No nearby Wi-Fi networks listed yet. Wi-Fi scanning requires Windows location permission when enforced by the operating system.
        </p>
      )}
    </section>
  );
}
