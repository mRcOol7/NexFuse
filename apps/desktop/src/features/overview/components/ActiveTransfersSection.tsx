import { Activity, ArrowRight } from "lucide-react";
import { Badge, Button, ProgressBar } from "@/components/ui";
import { MultipathVisualizer, type MultipathNode } from "@/components/charts";
import type { NavRouteId } from "@/constants/navigation";
import { formatBytes, formatTimestamp } from "@/utils/format";

export interface DashboardActiveTransfer {
  id: string;
  name: string;
  direction: string;
  peerLabel: string;
  state: string;
  transferredBytes?: number;
  totalBytes?: number;
  speedMibPerSec?: number;
  etaSeconds?: number;
  updatedAtMs?: number;
  paths?: MultipathNode[];
}

export interface ActiveTransfersSectionProps {
  transfers: readonly DashboardActiveTransfer[];
  onNavigate: (route: NavRouteId) => void;
}

function formatEta(seconds?: number): string {
  if (typeof seconds !== "number" || !Number.isFinite(seconds) || seconds < 0) {
    return "—";
  }
  if (seconds < 60) return `${Math.ceil(seconds)}s left`;
  const mins = Math.floor(seconds / 60);
  const secs = Math.round(seconds % 60);
  return `${mins}m ${secs}s left`;
}

export function ActiveTransfersSection({ transfers, onNavigate }: ActiveTransfersSectionProps) {
  if (transfers.length === 0) return null;

  return (
    <section
      aria-label="Active transfers"
      className="space-y-3 rounded-[var(--nf-radius-lg)] border border-[var(--nf-accent)]/30 bg-[var(--nf-surface)] p-5 shadow-[var(--nf-shadow-sm)]"
    >
      <div className="flex items-center justify-between gap-3">
        <div className="flex items-center gap-2">
          <Activity className="h-4 w-4 text-[var(--nf-accent)]" aria-hidden="true" />
          <h2 className="text-[16px] font-semibold text-[var(--nf-text)]">
            Active transfers ({transfers.length})
          </h2>
        </div>
        <Button variant="ghost" size="sm" onClick={() => onNavigate("transfers")}>
          View transfer details
          <ArrowRight className="h-3.5 w-3.5" aria-hidden="true" />
        </Button>
      </div>

      <div className="space-y-4">
        {transfers.map((item) => {
          const hasBytes =
            typeof item.transferredBytes === "number" &&
            typeof item.totalBytes === "number" &&
            item.totalBytes > 0;
          const pct = hasBytes
            ? Math.min(100, ((item.transferredBytes ?? 0) / (item.totalBytes ?? 1)) * 100)
            : 0;
          const tone =
            item.state === "Failed"
              ? "danger"
              : item.state === "Paused" || item.state === "Interrupted"
                ? "warning"
                : "accent";

          return (
            <div
              key={item.id}
              className="space-y-3 rounded-[var(--nf-radius-md)] border border-[var(--nf-border-subtle)] bg-[var(--nf-surface-muted)]/40 p-4"
            >
              <div className="flex items-start justify-between gap-3">
                <div className="min-w-0">
                  <p className="truncate text-[14px] font-semibold text-[var(--nf-text)]">
                    {item.name}
                  </p>
                  <p className="truncate text-[12px] text-[var(--nf-text-secondary)]">
                    {item.direction} · {item.peerLabel}
                    {item.updatedAtMs ? ` · Updated ${formatTimestamp(item.updatedAtMs)}` : ""}
                  </p>
                </div>
                <Badge tone={tone}>{item.state}</Badge>
              </div>

              {hasBytes ? (
                <div className="space-y-1.5">
                  <ProgressBar
                    value={pct}
                    label={`Progress for ${item.name}`}
                    tone={tone}
                  />
                  <div className="flex flex-wrap items-center justify-between gap-2 font-mono-data text-[12px] text-[var(--nf-text-secondary)]">
                    <span>
                      {formatBytes(item.transferredBytes ?? 0)} / {formatBytes(item.totalBytes ?? 0)}{" "}
                      ({pct.toFixed(1)}%)
                    </span>
                    <span>
                      {typeof item.speedMibPerSec === "number"
                        ? `${item.speedMibPerSec.toFixed(1)} MiB/s`
                        : "Measured speed unavailable"}
                      {" · "}
                      {formatEta(item.etaSeconds)}
                    </span>
                  </div>
                </div>
              ) : null}

              {item.paths && item.paths.length > 0 ? (
                <MultipathVisualizer
                  compact
                  peerConnected
                  senderLabel={item.direction === "Receive" ? item.peerLabel : "This device"}
                  receiverLabel={item.direction === "Receive" ? "This device" : item.peerLabel}
                  paths={item.paths}
                />
              ) : null}
            </div>
          );
        })}
      </div>
    </section>
  );
}
