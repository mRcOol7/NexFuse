import { Activity } from "lucide-react";
import { useTransferStore } from "@/stores/transferStore";
import { EmptyState } from "@/components/common/EmptyState";
import { TransferCard } from "@/components/common/cards";
import { AlertBanner } from "@/components/feedback/AlertBanner";
import { formatTimestamp } from "@/utils/format";

export function TransfersScreen() {
  const active = useTransferStore((s) => s.active);
  const error = useTransferStore((s) => s.error);
  const refresh = useTransferStore((s) => s.refresh);

  return (
    <div className="flex flex-col gap-4">
      {error ? (
        <AlertBanner
          tone="warning"
          title="Unable to check active transfers"
          description="Open NexFuse as a desktop app to monitor live and paused transfers."
          actionLabel="Retry"
          onAction={() => void refresh()}
        />
      ) : null}
      {active.length === 0 ? (
        <EmptyState
          icon={Activity}
          title="No active transfers"
          description="Running, paused, and resumable file transfers will appear here with live progress and connection details."
        />
      ) : (
        <div className="grid grid-cols-1 gap-3">
          {active.map((t) => (
            <TransferCard
              key={t.transfer_id}
              title={t.transfer_id}
              direction={t.direction}
              state={t.state}
              subtitle={`Updated ${formatTimestamp(t.updated_at_ms)}`}
            />
          ))}
        </div>
      )}
    </div>
  );
}
