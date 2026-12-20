import { History, RefreshCw } from "lucide-react";
import { useTransferStore } from "@/stores/transferStore";
import type { TransferSummaryItem } from "@/types/ipc";
import { EmptyState } from "@/components/common/EmptyState";
import { AlertBanner } from "@/components/feedback/AlertBanner";
import { Badge, Button, DataTable, type DataTableColumn } from "@/components/ui";
import { formatTimestamp } from "@/utils/format";

const COLUMNS: readonly DataTableColumn<TransferSummaryItem>[] = [
  {
    key: "transfer_id",
    header: "Transfer",
    render: (row) => (
      <span className="font-mono-data text-[13px] font-medium text-[var(--nf-text)]">
        {row.transfer_id}
      </span>
    ),
  },
  {
    key: "peer",
    header: "Device",
    render: (row) => (
      <span className="text-[13px] text-[var(--nf-text-secondary)]">{row.peer_id}</span>
    ),
  },
  {
    key: "direction",
    header: "Direction",
    render: (row) => (
      <span className="text-[13px] text-[var(--nf-text-secondary)]">{row.direction}</span>
    ),
  },
  {
    key: "state",
    header: "Status",
    render: (row) => (
      <Badge tone={row.state === "Completed" ? "success" : row.state === "Failed" ? "danger" : "neutral"}>
        {row.state}
      </Badge>
    ),
  },
  {
    key: "updated",
    header: "Updated",
    render: (row) => (
      <span className="text-[13px] text-[var(--nf-text-secondary)]">
        {formatTimestamp(row.updated_at_ms)}
      </span>
    ),
  },
];

export function HistoryScreen() {
  const history = useTransferStore((s) => s.history);
  const loading = useTransferStore((s) => s.loading);
  const error = useTransferStore((s) => s.error);
  const refresh = useTransferStore((s) => s.refresh);

  return (
    <div className="flex flex-col gap-4">
      <div className="flex items-center justify-between gap-3">
        <p className="text-[13px] text-[var(--nf-text-muted)]">
          Transfers saved on this device are kept locally and never uploaded.
        </p>
        <Button size="sm" onClick={() => void refresh()} disabled={loading}>
          <RefreshCw className="h-3.5 w-3.5" aria-hidden="true" />
          Refresh
        </Button>
      </div>

      {error ? (
        <AlertBanner
          tone="warning"
          title="Transfer history unavailable"
          description="Open NexFuse as a desktop app to browse your local transfer history."
          actionLabel="Retry"
          onAction={() => void refresh()}
        />
      ) : null}

      <DataTable
        columns={COLUMNS}
        rows={history}
        rowKey={(row) => row.transfer_id}
        empty={
          <EmptyState
            icon={History}
            title="No transfer history yet"
            description="Completed, failed, and cancelled transfers will appear here once you start transferring files."
          />
        }
      />
    </div>
  );
}
