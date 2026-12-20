import { cn } from "@/utils/cn";

export interface ProgressBarProps {
  value: number;
  max?: number;
  label?: string;
  tone?: "accent" | "success" | "warning" | "danger";
  className?: string;
}

const TONE_CLASSES: Record<NonNullable<ProgressBarProps["tone"]>, string> = {
  accent: "bg-[var(--nf-accent)]",
  success: "bg-[var(--nf-success)]",
  warning: "bg-[var(--nf-warning)]",
  danger: "bg-[var(--nf-danger)]",
};

export function ProgressBar({
  value,
  max = 100,
  label,
  tone = "accent",
  className,
}: ProgressBarProps) {
  const safeMax = max > 0 ? max : 100;
  const pct = Math.max(0, Math.min(100, (value / safeMax) * 100));

  return (
    <div
      role="progressbar"
      aria-label={label ?? "Progress"}
      aria-valuenow={Math.round(pct)}
      aria-valuemin={0}
      aria-valuemax={100}
      className={cn(
        "h-2 w-full overflow-hidden rounded-[var(--nf-radius-full)] bg-[var(--nf-surface-muted)]",
        className,
      )}
    >
      <div
        className={cn(
          "h-full rounded-[var(--nf-radius-full)] transition-[width] duration-[var(--nf-duration-normal)] ease-[var(--nf-ease)]",
          TONE_CLASSES[tone],
        )}
        style={{ width: `${pct}%` }}
      />
    </div>
  );
}
