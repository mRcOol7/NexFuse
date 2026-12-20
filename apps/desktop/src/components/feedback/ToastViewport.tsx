import { AlertCircle, AlertTriangle, CheckCircle2, Info, X } from "lucide-react";
import { useToastStore, type ToastTone } from "@/stores/toastStore";
import { IconButton } from "@/components/ui/button";

const TONE_ICON: Record<ToastTone, typeof Info> = {
  info: Info,
  success: CheckCircle2,
  warning: AlertTriangle,
  danger: AlertCircle,
};

const TONE_BORDER: Record<ToastTone, string> = {
  info: "border-[var(--nf-accent)]/30",
  success: "border-[var(--nf-success)]/35",
  warning: "border-[var(--nf-warning)]/35",
  danger: "border-[var(--nf-danger)]/35",
};

export function ToastViewport() {
  const items = useToastStore((s) => s.items);
  const dismiss = useToastStore((s) => s.dismiss);

  if (items.length === 0) return null;

  return (
    <div
      aria-live="polite"
      className="fixed bottom-4 right-4 z-50 flex w-80 flex-col gap-2"
    >
      {items.map((toast) => {
        const Icon = TONE_ICON[toast.tone];
        return (
          <div
            key={toast.id}
            className={`flex items-start gap-2.5 rounded-[var(--nf-radius-md)] border bg-[var(--nf-surface-elevated)] p-3.5 shadow-[var(--nf-shadow-md)] ${TONE_BORDER[toast.tone]}`}
          >
            <Icon className="mt-0.5 h-4 w-4 shrink-0 text-[var(--nf-text-secondary)]" aria-hidden="true" />
            <div className="min-w-0 flex-1">
              <p className="text-[13px] font-semibold text-[var(--nf-text)]">{toast.title}</p>
              {toast.message ? (
                <p className="mt-0.5 text-[12px] text-[var(--nf-text-secondary)]">
                  {toast.message}
                </p>
              ) : null}
            </div>
            <IconButton label="Dismiss notification" onClick={() => dismiss(toast.id)}>
              <X className="h-3.5 w-3.5" aria-hidden="true" />
            </IconButton>
          </div>
        );
      })}
    </div>
  );
}
