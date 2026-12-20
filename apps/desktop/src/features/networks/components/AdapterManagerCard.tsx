import { useState } from "react";
import { Cable, ChevronDown, ChevronUp, Smartphone, Wifi } from "lucide-react";
import { Badge, Button, Switch } from "@/components/ui";
import type { NetworkAdapterInfo, PathDecision } from "@/types/ipc";
import { formatLinkSpeed } from "@/utils/format";

export interface AdapterManagerCardProps {
  adapter: NetworkAdapterInfo;
  allowedForTransfers: boolean;
  manualMode: boolean;
  manualSelected: boolean;
  decision?: PathDecision;
  onToggleAllowed: (allow: boolean) => void;
  onToggleManual: (selected: boolean) => void;
  onRequestMeteredConsent: () => void;
}

export function AdapterManagerCard({
  adapter,
  allowedForTransfers,
  manualMode,
  manualSelected,
  decision,
  onToggleAllowed,
  onToggleManual,
  onRequestMeteredConsent,
}: AdapterManagerCardProps) {
  const [expanded, setExpanded] = useState(false);

  const Icon =
    adapter.kind === "WiFi"
      ? Wifi
      : adapter.kind === "UsbTetherOrMobile"
        ? Smartphone
        : Cable;

  const needsMeteredConsent =
    adapter.kind === "UsbTetherOrMobile" ||
    adapter.metered === "Metered" ||
    adapter.metered === "Unknown";

  const handleAllowChange = (next: boolean) => {
    if (next && needsMeteredConsent && adapter.metered === "Metered") {
      onRequestMeteredConsent();
      return;
    }
    onToggleAllowed(next);
  };

  return (
    <div className="rounded-[var(--nf-radius-lg)] border border-[var(--nf-border)] bg-[var(--nf-surface)] p-4 shadow-[var(--nf-shadow-xs)] transition-colors duration-[var(--nf-duration-fast)] hover:border-[var(--nf-border-strong)]">
      <div className="flex items-start justify-between gap-3">
        <div className="flex min-w-0 items-center gap-3">
          <div className="flex h-10 w-10 shrink-0 items-center justify-center rounded-[var(--nf-radius-md)] bg-[var(--nf-surface-muted)] text-[var(--nf-text-secondary)]">
            <Icon className="h-5 w-5" aria-hidden="true" />
          </div>
          <div className="min-w-0">
            <p className="truncate text-[14px] font-semibold text-[var(--nf-text)]">
              {adapter.friendly_name}
            </p>
            <p className="truncate text-[12px] text-[var(--nf-text-muted)]">
              {adapter.kind === "WiFi"
                ? "Wi-Fi"
                : adapter.kind === "UsbTetherOrMobile"
                  ? "USB / Mobile"
                  : adapter.kind}
              {adapter.is_up
                ? ` · Link ${formatLinkSpeed(adapter.link_speed_bps)}`
                : ""}
            </p>
          </div>
        </div>
        <div className="flex shrink-0 flex-wrap items-center justify-end gap-1.5">
          {adapter.metered === "Metered" ? (
            <Badge tone="warning">Metered</Badge>
          ) : adapter.metered === "Unknown" && adapter.kind !== "Loopback" ? (
            <Badge tone="neutral">Cost unknown</Badge>
          ) : null}
          <Badge tone={adapter.is_up ? "success" : "neutral"}>
            {adapter.is_up ? "Connected" : "Disconnected"}
          </Badge>
        </div>
      </div>

      <div className="mt-4 flex flex-wrap items-center justify-between gap-3 border-t border-[var(--nf-border-subtle)] pt-3">
        <div className="flex flex-wrap items-center gap-4">
          <label className="inline-flex items-center gap-2 text-[13px] text-[var(--nf-text-secondary)]">
            <Switch
              checked={allowedForTransfers}
              onCheckedChange={handleAllowChange}
              label={`Allow ${adapter.friendly_name} for NexFuse transfers`}
            />
            <span>Use for transfers</span>
          </label>
          {manualMode && allowedForTransfers ? (
            <label className="inline-flex items-center gap-2 text-[13px] text-[var(--nf-text-secondary)]">
              <Switch
                checked={manualSelected}
                onCheckedChange={onToggleManual}
                label={`Include ${adapter.friendly_name} in manual mode`}
              />
              <span>Selected</span>
            </label>
          ) : null}
        </div>

        <Button
          variant="ghost"
          size="sm"
          onClick={() => setExpanded((v) => !v)}
          aria-expanded={expanded}
        >
          {expanded ? "Hide details" : "Details"}
          {expanded ? (
            <ChevronUp className="h-3.5 w-3.5" aria-hidden="true" />
          ) : (
            <ChevronDown className="h-3.5 w-3.5" aria-hidden="true" />
          )}
        </Button>
      </div>

      {expanded ? (
        <dl className="mt-3 grid grid-cols-1 gap-2 rounded-[var(--nf-radius-md)] border border-[var(--nf-border-subtle)] bg-[var(--nf-surface-muted)]/50 p-3 text-[12px] sm:grid-cols-2">
          <div>
            <dt className="text-[var(--nf-text-muted)]">Adapter description</dt>
            <dd className="text-[var(--nf-text)]">{adapter.description}</dd>
          </div>
          <div>
            <dt className="text-[var(--nf-text-muted)]">Interface index</dt>
            <dd className="font-mono-data text-[var(--nf-text)]">
              {adapter.interface_index}
            </dd>
          </div>
          <div>
            <dt className="text-[var(--nf-text-muted)]">IPv4 addresses</dt>
            <dd className="font-mono-data text-[var(--nf-text)]">
              {adapter.ipv4_addresses.length > 0
                ? adapter.ipv4_addresses.join(", ")
                : "None"}
            </dd>
          </div>
          <div>
            <dt className="text-[var(--nf-text-muted)]">IPv6 addresses</dt>
            <dd className="truncate font-mono-data text-[var(--nf-text)]">
              {adapter.ipv6_addresses.length > 0
                ? adapter.ipv6_addresses.join(", ")
                : "None"}
            </dd>
          </div>
          <div>
            <dt className="text-[var(--nf-text-muted)]">Measured transfer speed</dt>
            <dd className="text-[var(--nf-text-secondary)]">
              Not yet measured (requires active peer transfer)
            </dd>
          </div>
          <div>
            <dt className="text-[var(--nf-text-muted)]">Path eligibility</dt>
            <dd className="text-[var(--nf-text-secondary)]">
              {decision ? decision.reason : allowedForTransfers ? "Awaiting peer reachability check" : "Disabled by user for NexFuse"}
            </dd>
          </div>
        </dl>
      ) : null}
    </div>
  );
}
