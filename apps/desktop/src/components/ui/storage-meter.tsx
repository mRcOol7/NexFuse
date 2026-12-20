import { HardDrive } from "lucide-react";
import { ProgressBar } from "@/components/ui/progress";
import { formatBytes } from "@/utils/format";

export interface StorageMeterProps {
  label: string;
  availableBytes: number;
  requiredBytes?: number;
}

export function StorageMeter({ label, availableBytes, requiredBytes }: StorageMeterProps) {
  const hasRequirement = typeof requiredBytes === "number" && requiredBytes > 0;
  const ratio = hasRequirement ? Math.min(100, (requiredBytes / Math.max(availableBytes, 1)) * 100) : 0;
  const tone = ratio > 90 ? "danger" : ratio > 70 ? "warning" : "success";

  return (
    <div className="space-y-2 rounded-[var(--nf-radius-md)] border border-[var(--nf-border-subtle)] bg-[var(--nf-surface-muted)]/50 p-3.5">
      <div className="flex items-center justify-between gap-2 text-[13px]">
        <span className="inline-flex items-center gap-1.5 font-medium text-[var(--nf-text)]">
          <HardDrive className="h-4 w-4 text-[var(--nf-text-muted)]" aria-hidden="true" />
          <span className="truncate">{label}</span>
        </span>
        <span className="font-mono-data text-[12px] text-[var(--nf-text-secondary)]">
          {formatBytes(availableBytes)} free
        </span>
      </div>
      {hasRequirement ? (
        <>
          <ProgressBar value={ratio} label="Storage capacity usage" tone={tone} />
          <p className="text-[12px] text-[var(--nf-text-muted)]">
            Needs {formatBytes(requiredBytes)} ({Math.round(ratio)}% of available space)
          </p>
        </>
      ) : null}
    </div>
  );
}
