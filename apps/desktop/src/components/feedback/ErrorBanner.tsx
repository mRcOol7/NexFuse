import { AlertCircle } from "lucide-react";
import type { ApiError } from "@/types/ipc";

export interface ErrorBannerProps {
  error: ApiError;
}

export function ErrorBanner({ error }: ErrorBannerProps) {
  return (
    <div
      role="alert"
      className="flex items-start gap-2.5 rounded-[var(--nf-radius-md)] border border-[var(--nf-danger)]/30 bg-[var(--nf-danger-soft)] px-4 py-3 text-sm text-[var(--nf-danger)]"
    >
      <AlertCircle className="mt-0.5 h-4 w-4 shrink-0" aria-hidden="true" />
      <div className="space-y-0.5">
        <p className="font-medium">{error.code}</p>
        <p className="text-xs opacity-90">{error.message}</p>
      </div>
    </div>
  );
}
