import { useState, type ReactNode } from "react";
import { cn } from "@/utils/cn";

export interface TooltipProps {
  content: string;
  side?: "right" | "top" | "bottom";
  disabled?: boolean;
  children: ReactNode;
}

export function Tooltip({ content, side = "top", disabled = false, children }: TooltipProps) {
  const [open, setOpen] = useState(false);

  if (disabled) return <>{children}</>;

  const posClass =
    side === "right"
      ? "left-full top-1/2 ml-2 -translate-y-1/2"
      : side === "bottom"
        ? "left-1/2 top-full mt-2 -translate-x-1/2"
        : "bottom-full left-1/2 mb-2 -translate-x-1/2";

  return (
    <span
      className="relative inline-flex w-full"
      onMouseEnter={() => setOpen(true)}
      onMouseLeave={() => setOpen(false)}
      onFocus={() => setOpen(true)}
      onBlur={() => setOpen(false)}
    >
      {children}
      {open ? (
        <span
          role="tooltip"
          className={cn(
            "pointer-events-none absolute z-50 whitespace-nowrap rounded-[var(--nf-radius-sm)] bg-[var(--nf-navy)] px-2.5 py-1 text-[12px] font-medium text-white shadow-[var(--nf-shadow-md)]",
            posClass,
          )}
        >
          {content}
        </span>
      ) : null}
    </span>
  );
}
