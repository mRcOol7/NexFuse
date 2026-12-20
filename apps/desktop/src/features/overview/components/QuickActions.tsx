import { ArrowDownToLine, ArrowUpFromLine } from "lucide-react";
import { Button } from "@/components/ui";
import type { NavRouteId } from "@/constants/navigation";

export interface QuickActionsProps {
  onNavigate: (route: NavRouteId) => void;
}

export function QuickActions({ onNavigate }: QuickActionsProps) {
  return (
    <section
      aria-label="Primary actions"
      className="grid grid-cols-1 gap-4 md:grid-cols-2"
    >
      <div className="flex flex-col justify-between gap-4 rounded-[var(--nf-radius-lg)] border border-[var(--nf-accent)]/25 bg-[var(--nf-surface)] p-5 shadow-[var(--nf-shadow-xs)] transition-colors duration-[var(--nf-duration-fast)] hover:border-[var(--nf-accent)]/50">
        <div className="flex items-start gap-4">
          <div className="flex h-12 w-12 shrink-0 items-center justify-center rounded-[var(--nf-radius-md)] bg-[var(--nf-accent-soft)] text-[var(--nf-accent)]">
            <ArrowUpFromLine className="h-6 w-6" aria-hidden="true" />
          </div>
          <div className="min-w-0">
            <h2 className="text-[17px] font-semibold text-[var(--nf-text)]">
              Send files
            </h2>
            <p className="mt-1 text-[13px] leading-relaxed text-[var(--nf-text-secondary)]">
              Send files and folders directly to nearby devices over your local network.
            </p>
          </div>
        </div>
        <div className="flex items-center justify-between gap-3">
          <span className="text-[12px] text-[var(--nf-text-muted)]">
            Offline · Encrypted
          </span>
          <Button variant="primary" size="sm" onClick={() => onNavigate("send")}>
            Open Send
          </Button>
        </div>
      </div>

      <div className="flex flex-col justify-between gap-4 rounded-[var(--nf-radius-lg)] border border-[var(--nf-accent-cyan)]/25 bg-[var(--nf-surface)] p-5 shadow-[var(--nf-shadow-xs)] transition-colors duration-[var(--nf-duration-fast)] hover:border-[var(--nf-accent-cyan)]/50">
        <div className="flex items-start gap-4">
          <div className="flex h-12 w-12 shrink-0 items-center justify-center rounded-[var(--nf-radius-md)] bg-[var(--nf-accent-cyan)]/12 text-[var(--nf-accent-cyan)]">
            <ArrowDownToLine className="h-6 w-6" aria-hidden="true" />
          </div>
          <div className="min-w-0">
            <h2 className="text-[17px] font-semibold text-[var(--nf-text)]">
              Receive files
            </h2>
            <p className="mt-1 text-[13px] leading-relaxed text-[var(--nf-text-secondary)]">
              Receive from nearby devices and choose where incoming files are saved.
            </p>
          </div>
        </div>
        <div className="flex items-center justify-between gap-3">
          <span className="text-[12px] text-[var(--nf-text-muted)]">
            Approval required
          </span>
          <Button variant="secondary" size="sm" onClick={() => onNavigate("receive")}>
            Open Receive
          </Button>
        </div>
      </div>
    </section>
  );
}
