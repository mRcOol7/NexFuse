import { Cable, Laptop, Wifi } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { ProgressBar } from "@/components/ui/progress";
import { formatLinkSpeed } from "@/utils/format";

export interface NetworkCardProps {
  name: string;
  description: string;
  kind: "Ethernet" | "WiFi" | "UsbTetherOrMobile" | "Loopback" | "Other";
  isUp: boolean;
  linkSpeedBps: number;
  addresses: string[];
}

export function NetworkCard({
  name,
  description,
  kind,
  isUp,
  linkSpeedBps,
  addresses,
}: NetworkCardProps) {
  const Icon = kind === "WiFi" ? Wifi : Cable;

  return (
    <div className="rounded-[var(--nf-radius-lg)] border border-[var(--nf-border)] bg-[var(--nf-surface)] p-4 shadow-[var(--nf-shadow-xs)] transition-colors duration-[var(--nf-duration-fast)] hover:border-[var(--nf-border-strong)]">
      <div className="flex items-start justify-between gap-3">
        <div className="flex min-w-0 items-center gap-3">
          <div className="flex h-9 w-9 shrink-0 items-center justify-center rounded-[var(--nf-radius-md)] bg-[var(--nf-surface-muted)] text-[var(--nf-text-secondary)]">
            <Icon className="h-4 w-4" aria-hidden="true" />
          </div>
          <div className="min-w-0">
            <p className="truncate text-[14px] font-semibold text-[var(--nf-text)]">{name}</p>
            <p className="truncate text-[12px] text-[var(--nf-text-muted)]">{description}</p>
          </div>
        </div>
        <Badge tone={isUp ? "success" : "neutral"}>{isUp ? "Connected" : "Disconnected"}</Badge>
      </div>
      <div className="mt-3 flex items-center justify-between text-[12px] text-[var(--nf-text-secondary)]">
        <span>{kind === "WiFi" ? "Wi-Fi" : kind}</span>
        <span className="font-mono-data">{formatLinkSpeed(linkSpeedBps)}</span>
      </div>
      {addresses.length > 0 ? (
        <p className="mt-1.5 truncate font-mono-data text-[12px] text-[var(--nf-text-muted)]">
          {addresses.join(", ")}
        </p>
      ) : null}
    </div>
  );
}

export interface DeviceCardProps {
  name: string;
  os: string;
  address: string;
  trusted?: boolean;
}

export function DeviceCard({ name, os, address, trusted = false }: DeviceCardProps) {
  return (
    <div className="flex items-center justify-between gap-3 rounded-[var(--nf-radius-lg)] border border-[var(--nf-border)] bg-[var(--nf-surface)] p-4 shadow-[var(--nf-shadow-xs)] transition-colors duration-[var(--nf-duration-fast)] hover:border-[var(--nf-border-strong)]">
      <div className="flex min-w-0 items-center gap-3">
        <div className="flex h-9 w-9 shrink-0 items-center justify-center rounded-[var(--nf-radius-md)] bg-[var(--nf-accent-soft)] text-[var(--nf-accent-text)]">
          <Laptop className="h-4 w-4" aria-hidden="true" />
        </div>
        <div className="min-w-0">
          <p className="truncate text-[14px] font-semibold text-[var(--nf-text)]">{name}</p>
          <p className="truncate text-[12px] text-[var(--nf-text-muted)]">{os}</p>
        </div>
      </div>
      <div className="flex items-center gap-2.5">
        <span className="hidden font-mono-data text-[12px] text-[var(--nf-text-secondary)] sm:inline">
          {address}
        </span>
        <Badge tone={trusted ? "success" : "neutral"}>{trusted ? "Trusted" : "Nearby"}</Badge>
      </div>
    </div>
  );
}

export interface TransferCardProps {
  title: string;
  direction: string;
  state: string;
  progressPct?: number;
  subtitle?: string;
}

export function TransferCard({
  title,
  direction,
  state,
  progressPct,
  subtitle,
}: TransferCardProps) {
  const tone =
    state === "Completed" ? "success" : state === "Failed" ? "danger" : "accent";
  return (
    <div className="space-y-3 rounded-[var(--nf-radius-lg)] border border-[var(--nf-border)] bg-[var(--nf-surface)] p-4 shadow-[var(--nf-shadow-xs)]">
      <div className="flex items-start justify-between gap-3">
        <div className="min-w-0">
          <p className="truncate text-[14px] font-semibold text-[var(--nf-text)]">{title}</p>
          <p className="text-[12px] text-[var(--nf-text-muted)]">
            {direction}
            {subtitle ? ` · ${subtitle}` : ""}
          </p>
        </div>
        <Badge tone={tone}>{state}</Badge>
      </div>
      {typeof progressPct === "number" ? (
        <ProgressBar
          value={progressPct}
          label={`Transfer progress for ${title}`}
          tone={tone === "danger" ? "danger" : tone === "success" ? "success" : "accent"}
        />
      ) : null}
    </div>
  );
}
