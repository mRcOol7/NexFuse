import { Activity } from "lucide-react";
import { useTransferStore } from "@/stores/transferStore";
import { EmptyState } from "@/components/common/EmptyState";
import { Badge } from "@/components/ui/badge";
import { ErrorBanner } from "@/components/feedback/ErrorBanner";
import { formatTimestamp } from "@/utils/format";

export function TransfersScreen() {
  const active = useTransferStore((s) => s.active);
  const error = useTransferStore((s) => s.error);

  return (
    <div className="flex flex-col gap-4">
      {error ? <ErrorBanner error={error} /> : null}
      {active.length === 0 ? (
        <EmptyState
          icon={Activity}
          title="No active transfers"
          description="When transfers are running, paused, or awaiting recovery, real-time progress, per-path goodput, and safe pause/resume/cancel controls will appear here."
          statusNote="Live progress events are wired on channel nexfuse://backend-event with bounded throttling."
        />
      ) : (
        <div className="overflow-hidden rounded-[var(--nf-radius-lg)] border border-[var(--nf-border)] bg-[var(--nf-surface)]">
          <table className="w-full text-left text-sm">
            <thead className="border-b border-[var(--nf-border)] bg-[var(--nf-surface-muted)] text-xs text-[var(--nf-text-secondary)]">
              <tr>
                <th className="px-4 py-2.5 font-medium">Transfer ID</th>
                <th className="px-4 py-2.5 font-medium">Direction</th>
                <th className="px-4 py-2.5 font-medium">State</th>
                <th className="px-4 py-2.5 font-medium">Updated</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-[var(--nf-border-subtle)]">
              {active.map((t) => (
                <tr key={t.transfer_id}>
                  <td className="px-4 py-3 font-mono-data text-xs">{t.transfer_id}</td>
                  <td className="px-4 py-3 text-xs">{t.direction}</td>
                  <td className="px-4 py-3">
                    <Badge tone="accent">{t.state}</Badge>
                  </td>
                  <td className="px-4 py-3 text-xs text-[var(--nf-text-secondary)]">
                    {formatTimestamp(t.updated_at_ms)}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </div>
  );
}
