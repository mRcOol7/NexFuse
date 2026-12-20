import { cn } from "@/utils/cn";

export interface SwitchProps {
  checked: boolean;
  onCheckedChange: (checked: boolean) => void;
  label: string;
  disabled?: boolean;
}

export function Switch({ checked, onCheckedChange, label, disabled = false }: SwitchProps) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={label}
      disabled={disabled}
      onClick={() => onCheckedChange(!checked)}
      className={cn(
        "relative inline-flex h-5 w-9 shrink-0 items-center rounded-[var(--nf-radius-full)] border transition-colors duration-[var(--nf-duration-fast)] cursor-pointer disabled:cursor-not-allowed disabled:opacity-50",
        checked
          ? "border-[var(--nf-accent)] bg-[var(--nf-accent)]"
          : "border-[var(--nf-border-strong)] bg-[var(--nf-surface-muted)]",
      )}
    >
      <span
        className={cn(
          "inline-block h-3.5 w-3.5 rounded-full bg-white shadow-sm transition-transform duration-[var(--nf-duration-fast)]",
          checked ? "translate-x-4.5" : "translate-x-0.5",
        )}
      />
    </button>
  );
}
