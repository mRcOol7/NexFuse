import { ChevronDown } from "lucide-react";
import type { SelectHTMLAttributes } from "react";
import { cn } from "@/utils/cn";

export interface SelectOption {
  value: string;
  label: string;
}

export interface SelectProps extends SelectHTMLAttributes<HTMLSelectElement> {
  options: readonly SelectOption[];
}

export function Select({ options, className, ...props }: SelectProps) {
  return (
    <div className="relative inline-flex items-center">
      <select
        className={cn(
          "h-9 appearance-none rounded-[var(--nf-radius-sm)] border border-[var(--nf-border)] bg-[var(--nf-surface)] pl-3 pr-8 text-[14px] text-[var(--nf-text)] shadow-[var(--nf-shadow-xs)] transition-colors duration-[var(--nf-duration-fast)] hover:border-[var(--nf-border-strong)] disabled:opacity-50",
          className,
        )}
        {...props}
      >
        {options.map((opt) => (
          <option key={opt.value} value={opt.value}>
            {opt.label}
          </option>
        ))}
      </select>
      <ChevronDown
        className="pointer-events-none absolute right-2.5 h-4 w-4 text-[var(--nf-text-muted)]"
        aria-hidden="true"
      />
    </div>
  );
}
