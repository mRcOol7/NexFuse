import { History, RefreshCw } from "lucide-react";
import { useTransferStore } from "@/stores/transferStore";
import { EmptyState } from "@/components/common/EmptyState";
import { ErrorBanner } from "@/components/feedback/ErrorBanner";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { formatTimestamp } from "@/utils/format";

export function HistoryScreen() {
  const history = useTransferStore((s) => s.history);
  const loading = useTransferStore((s) => s.loading);
  const error = useTransferStore((s) => s.error);
  const refresh = useTransferStore((s) => s.refresh);

  return (
    <div className="flex flex-col gap-4">
      <div className="flex items-center justify-between">
        <p className="text-xs text-[var(--nf-text-muted)]">
          Persisted records loaded from the local SQLite transfer journal.
        </p>
        <Button size="sm" onClick={() => void refresh()} disabled={loading}>
          <RefreshCw className="h-3.5 w-3.5" aria-hidden="true" />
          Refresh
        </Button>
      </div>

      {error ? <ErrorBanner error={error} /> : null}

      {history.length === 0 ? (
        <EmptyState
          icon={History}
          title="No transfer history recorded"
          description="Completed, failed, and cancelled transfers stored in the local NexFuse SQLite journal will appear here automatically."
        />
      ) : (
        <div className="overflow-hidden rounded-[var(--nf-radius-lg)] border border-[var(--nf-border)] bg-[var(--nf-surface)]">
          <table className="w-full text-left text-sm">
            <thead className="border-b border-[var(--nf-border)] bg-[var(--nf-surface-muted)] text-xs text-[var(--nf-text-secondary)]">
              <tr>
                <th className="px-4 py-2.5 font-medium">Transfer ID</th>
                <th className="px-4 py-2.5 font-medium">Peer</th>
                <th className="px-4 py-2.5 font-medium">Direction</th>
                <th className="px-4 py-2.5 font-medium">State</th>
                <th className="px-4 py-2.5 font-medium">Updated</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-[var(--nf-border-subtle)]">
              {history.map((item) => (
                <tr key={item.transfer_id}>
                  <td className="px-4 py-3 font-mono-data text-xs">{item.transfer_id}</td>
                  <td className="px-4 py-3 text-xs text-[var(--nf-text-secondary)]">
                    {item.peer_id}
                  </td>
                  <td className="px-4 py-3 text-xs">{item.direction}</td>
                  <td className="px-4 py-3">
                    <Badge tone={item.state === "Completed" ? "success" : "neutral"}>
                      {item.state}
                    </Badge>
                  </td>
                  <td className="px-4 py-3 text-xs text-[var(--nf-text-secondary)]">
                    {formatTimestamp(item.updated_at_ms)}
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
