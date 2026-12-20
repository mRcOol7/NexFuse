import { ArrowRight, File, History } from "lucide-react";
import { Badge, Button } from "@/components/ui";
import type { NavRouteId } from "@/constants/navigation";
import type { TransferSummaryItem } from "@/types/ipc";
import { formatTimestamp } from "@/utils/format";

export interface RecentTransfersSectionProps {
  items: readonly TransferSummaryItem[];
  unavailable: boolean;
  onNavigate: (route: NavRouteId) => void;
}

export function RecentTransfersSection({
  items,
  unavailable,
  onNavigate,
}: RecentTransfersSectionProps) {
  const recent = items.slice(0, 5);

  return (
    <section
      aria-label="Recent transfers"
      className="flex flex-col gap-3 rounded-[var(--nf-radius-lg)] border border-[var(--nf-border)] bg-[var(--nf-surface)] p-5 shadow-[var(--nf-shadow-xs)]"
    >
      <div className="flex items-center justify-between gap-3">
        <div className="flex items-center gap-2">
          <History className="h-4 w-4 text-[var(--nf-text-secondary)]" aria-hidden="true" />
          <h2 className="text-[16px] font-semibold text-[var(--nf-text)]">
            Recent transfers
          </h2>
        </div>
        <Button variant="ghost" size="sm" onClick={() => onNavigate("history")}>
          View full history
          <ArrowRight className="h-3.5 w-3.5" aria-hidden="true" />
        </Button>
      </div>

      {unavailable ? (
        <p className="text-[13px] text-[var(--nf-text-secondary)]">
          Transfer history is unavailable outside the desktop app.
        </p>
      ) : recent.length === 0 ? (
        <p className="text-[13px] text-[var(--nf-text-secondary)]">
          No recent transfers yet. Completed and interrupted transfers will appear here.
        </p>
      ) : (
        <ul className="divide-y divide-[var(--nf-border-subtle)]">
          {recent.map((row) => (
            <li
              key={row.transfer_id}
              className="flex items-center justify-between gap-3 py-2.5"
            >
              <div className="flex min-w-0 items-center gap-3">
                <div className="flex h-8 w-8 shrink-0 items-center justify-center rounded-[var(--nf-radius-sm)] bg-[var(--nf-surface-muted)] text-[var(--nf-text-secondary)]">
                  <File className="h-4 w-4" aria-hidden="true" />
                </div>
                <div className="min-w-0">
                  <p className="truncate font-mono-data text-[13px] font-medium text-[var(--nf-text)]">
                    {row.transfer_id}
                  </p>
                  <p className="truncate text-[12px] text-[var(--nf-text-muted)]">
                    {row.direction} · {formatTimestamp(row.updated_at_ms)}
                  </p>
                </div>
              </div>
              <Badge
                tone={
                  row.state === "Completed"
                    ? "success"
                    : row.state === "Failed"
                      ? "danger"
                      : "neutral"
                }
              >
                {row.state}
              </Badge>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
