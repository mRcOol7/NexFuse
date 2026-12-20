import type { LucideIcon } from "lucide-react";
import type { ReactNode } from "react";

export interface EmptyStateProps {
  icon: LucideIcon;
  title: string;
  description: string;
  note?: string;
  action?: ReactNode;
}

export function EmptyState({ icon: Icon, title, description, note, action }: EmptyStateProps) {
  return (
    <div className="flex flex-col items-start gap-4 rounded-[var(--nf-radius-lg)] border border-[var(--nf-border)] bg-[var(--nf-surface)] p-7 shadow-[var(--nf-shadow-xs)]">
      <div className="flex h-11 w-11 items-center justify-center rounded-[var(--nf-radius-md)] bg-[var(--nf-accent-soft)] text-[var(--nf-accent-text)]">
        <Icon className="h-5 w-5" aria-hidden="true" />
      </div>
      <div className="space-y-1.5">
        <h2 className="text-[17px] font-semibold text-[var(--nf-text)]">{title}</h2>
        <p className="max-w-xl text-[14px] leading-relaxed text-[var(--nf-text-secondary)]">
          {description}
        </p>
      </div>
      {note ? (
        <p className="rounded-[var(--nf-radius-sm)] border border-[var(--nf-border-subtle)] bg-[var(--nf-surface-muted)] px-3 py-1.5 text-[12px] text-[var(--nf-text-muted)]">
          {note}
        </p>
      ) : null}
      {action ? <div className="pt-1">{action}</div> : null}
    </div>
  );
}
