import { Cable, Smartphone, Usb, Wifi } from "lucide-react";
import { cn } from "@/utils/cn";

export type PathKind = "Ethernet" | "WiFi" | "Hotspot" | "UsbTether";
export type PathState =
  | "connected"
  | "selected"
  | "checking"
  | "reachable"
  | "active"
  | "transferring"
  | "degraded"
  | "idle"
  | "standby"
  | "failed"
  | "disconnected";

export interface MultipathNode {
  id: string;
  label: string;
  kind: PathKind;
  state: PathState;
  measuredMibPerSec?: number;
  sharePct?: number;
}

export interface MultipathVisualizerProps {
  paths: readonly MultipathNode[];
  senderLabel?: string;
  receiverLabel?: string;
  peerConnected?: boolean;
  compact?: boolean;
}

const PATH_META: Record<PathKind, { icon: typeof Wifi; colorVar: string }> = {
  Ethernet: { icon: Cable, colorVar: "var(--nf-accent)" },
  WiFi: { icon: Wifi, colorVar: "var(--nf-accent-cyan)" },
  Hotspot: { icon: Smartphone, colorVar: "var(--nf-warning)" },
  UsbTether: { icon: Usb, colorVar: "var(--nf-success)" },
};

const STATE_LABEL: Record<PathState, string> = {
  connected: "Local only",
  selected: "Selected",
  checking: "Checking peer…",
  reachable: "Peer reachable",
  active: "Active",
  transferring: "Transferring",
  degraded: "Degraded",
  idle: "Idle",
  standby: "Standby",
  failed: "Failed",
  disconnected: "Disconnected",
};

/**
 * Compact visual identity showing independent local network paths converging
 * between sender and receiver. Uses muted dashed lines when no peer is
 * connected or verified, animates strictly during active transfers, and
 * never fabricates throughput or sums negotiated link speeds.
 */
export function MultipathVisualizer({
  paths,
  senderLabel = "This device",
  receiverLabel = "No peer connected",
  peerConnected = false,
  compact = false,
}: MultipathVisualizerProps) {
  const active = paths.some((p) => p.state === "transferring" || p.state === "active");

  return (
    <div
      aria-label="Network path overview"
      className={cn(
        "rounded-[var(--nf-radius-lg)] border border-[var(--nf-border)] bg-[var(--nf-surface)] shadow-[var(--nf-shadow-xs)]",
        compact ? "p-4" : "p-5",
      )}
    >
      <div className="flex items-center justify-between gap-3">
        <div className="min-w-0">
          <h3 className="text-[15px] font-semibold text-[var(--nf-text)]">
            Multi-path link
          </h3>
          <p className="truncate text-[12px] text-[var(--nf-text-muted)]">
            {active
              ? "Combining verified paths for this transfer"
              : peerConnected
                ? "Peer reachable — waiting for transfer"
                : paths.length > 0
                  ? "Local adapters detected — no peer connected yet"
                  : "No active peer or transfer yet"}
          </p>
        </div>
        <span className="shrink-0 rounded-[var(--nf-radius-full)] bg-[var(--nf-surface-muted)] px-2.5 py-0.5 text-[12px] font-medium text-[var(--nf-text-secondary)]">
          {active ? "Active" : peerConnected ? "Standby" : "No peer"}
        </span>
      </div>

      <div className="mt-4 grid grid-cols-1 items-center gap-4 md:grid-cols-[120px_1fr_130px]">
        <div className="rounded-[var(--nf-radius-md)] border border-[var(--nf-border-subtle)] bg-[var(--nf-surface-muted)] px-3 py-2 text-center">
          <p className="truncate text-[12px] font-semibold text-[var(--nf-text)]">
            {senderLabel}
          </p>
          <p className="text-[11px] text-[var(--nf-text-muted)]">Sender</p>
        </div>

        <div className="flex flex-col gap-2.5">
          {paths.length === 0 ? (
            <div className="flex items-center gap-2 py-1">
              <div className="h-[2px] flex-1 border-t-2 border-dashed border-[var(--nf-border-strong)]" />
              <span className="text-[12px] text-[var(--nf-text-muted)]">
                Waiting for connection
              </span>
              <div className="h-[2px] flex-1 border-t-2 border-dashed border-[var(--nf-border-strong)]" />
            </div>
          ) : (
            paths.map((p) => {
              const meta = PATH_META[p.kind];
              const Icon = meta.icon;
              const isFlowing = p.state === "transferring" || p.state === "active";
              const isVerifiedSolid = isFlowing || p.state === "reachable";
              const isFailed = p.state === "failed" || p.state === "disconnected";
              const barPct =
                typeof p.sharePct === "number" && p.sharePct >= 0
                  ? Math.min(100, Math.max(4, p.sharePct))
                  : 100;

              return (
                <div key={p.id} className="space-y-1">
                  <div className="flex items-center justify-between gap-2 text-[12px]">
                    <span className="inline-flex min-w-0 items-center gap-1.5 font-medium text-[var(--nf-text)]">
                      <Icon
                        className="h-3.5 w-3.5 shrink-0"
                        style={{
                          color: isFailed
                            ? "var(--nf-danger)"
                            : !peerConnected && !isFlowing
                              ? "var(--nf-text-muted)"
                              : meta.colorVar,
                        }}
                        aria-hidden="true"
                      />
                      <span className="truncate">{p.label}</span>
                    </span>
                    <span className="shrink-0 font-mono-data text-[11px] text-[var(--nf-text-secondary)]">
                      {isFlowing && typeof p.measuredMibPerSec === "number"
                        ? `${p.measuredMibPerSec.toFixed(1)} MiB/s`
                        : STATE_LABEL[p.state]}
                    </span>
                  </div>
                  {isVerifiedSolid && peerConnected ? (
                    <div className="h-2 w-full overflow-hidden rounded-[var(--nf-radius-full)] bg-[var(--nf-surface-muted)]">
                      <div
                        className={cn(
                          "h-full rounded-[var(--nf-radius-full)] transition-[width] duration-[var(--nf-duration-normal)]",
                          isFlowing && "nf-path-active",
                        )}
                        style={{
                          width: `${barPct}%`,
                          backgroundColor: meta.colorVar,
                        }}
                      />
                    </div>
                  ) : (
                    <div
                      data-testid="dashed-inactive-path"
                      className={cn(
                        "h-0 w-full border-t-2 border-dashed",
                        isFailed
                          ? "border-[var(--nf-danger)]/50"
                          : p.state === "degraded"
                            ? "border-[var(--nf-warning)]/60"
                            : "border-[var(--nf-border-strong)]",
                      )}
                    />
                  )}
                </div>
              );
            })
          )}
        </div>

        <div className="rounded-[var(--nf-radius-md)] border border-[var(--nf-border-subtle)] bg-[var(--nf-surface-muted)] px-3 py-2 text-center">
          <p className="truncate text-[12px] font-semibold text-[var(--nf-text)]">
            {receiverLabel}
          </p>
          <p className="text-[11px] text-[var(--nf-text-muted)]">Receiver</p>
        </div>
      </div>
    </div>
  );
}
