import { AlertCircle, AlertTriangle, RefreshCw } from "lucide-react";
import type { ReactNode } from "react";
import { Button } from "@/components/ui/button";

export interface AlertBannerProps {
  tone?: "error" | "warning";
  title: string;
  description: string;
  actionLabel?: string;
  onAction?: () => void;
  details?: ReactNode;
}

export function AlertBanner({
  tone = "error",
  title,
  description,
  actionLabel,
  onAction,
  details,
}: AlertBannerProps) {
  const isWarning = tone === "warning";
  const Icon = isWarning ? AlertTriangle : AlertCircle;

  return (
    <div
      role={isWarning ? "status" : "alert"}
      className={
        isWarning
          ? "flex items-start justify-between gap-3 rounded-[var(--nf-radius-md)] border border-[var(--nf-warning)]/30 bg-[var(--nf-warning-soft)] px-4 py-3 text-[var(--nf-warning)]"
          : "flex items-start justify-between gap-3 rounded-[var(--nf-radius-md)] border border-[var(--nf-danger)]/30 bg-[var(--nf-danger-soft)] px-4 py-3 text-[var(--nf-danger)]"
      }
    >
      <div className="flex items-start gap-2.5">
        <Icon className="mt-0.5 h-4 w-4 shrink-0" aria-hidden="true" />
        <div className="space-y-0.5">
          <p className="text-[13px] font-semibold">{title}</p>
          <p className="text-[12px] leading-relaxed opacity-90">{description}</p>
          {details ? <div className="mt-1">{details}</div> : null}
        </div>
      </div>
      {actionLabel && onAction ? (
        <Button size="sm" variant="secondary" onClick={onAction} className="shrink-0">
          <RefreshCw className="h-3.5 w-3.5" aria-hidden="true" />
          {actionLabel}
        </Button>
      ) : null}
    </div>
  );
}
