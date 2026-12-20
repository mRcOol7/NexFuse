import type { LucideIcon } from "lucide-react";

export interface EmptyStateProps {
  icon: LucideIcon;
  title: string;
  description: string;
  statusNote?: string;
}

export function EmptyState({ icon: Icon, title, description, statusNote }: EmptyStateProps) {
  return (
    <div className="flex flex-col items-start gap-3 rounded-[var(--nf-radius-lg)] border border-[var(--nf-border)] bg-[var(--nf-surface)] p-6">
      <div className="flex h-10 w-10 items-center justify-center rounded-[var(--nf-radius-md)] bg-[var(--nf-surface-muted)] text-[var(--nf-text-secondary)]">
        <Icon className="h-5 w-5" aria-hidden="true" />
      </div>
      <div className="space-y-1">
        <h2 className="text-base font-semibold text-[var(--nf-text)]">{title}</h2>
        <p className="max-w-xl text-sm leading-relaxed text-[var(--nf-text-secondary)]">
          {description}
        </p>
      </div>
      {statusNote ? (
        <p className="rounded-[var(--nf-radius-sm)] bg-[var(--nf-surface-muted)] px-3 py-1.5 text-xs text-[var(--nf-text-muted)]">
          {statusNote}
        </p>
      ) : null}
    </div>
  );
}
