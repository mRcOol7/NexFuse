import { cva, type VariantProps } from "class-variance-authority";
import type { HTMLAttributes } from "react";
import { cn } from "@/utils/cn";

const badgeVariants = cva(
  "inline-flex items-center gap-1.5 rounded-full px-2.5 py-0.5 text-xs font-medium",
  {
    variants: {
      tone: {
        neutral: "bg-[var(--nf-surface-muted)] text-[var(--nf-text-secondary)]",
        accent: "bg-[var(--nf-accent-soft)] text-[var(--nf-accent-text)]",
        success: "bg-[var(--nf-success-soft)] text-[var(--nf-success)]",
        warning: "bg-[var(--nf-warning-soft)] text-[var(--nf-warning)]",
        danger: "bg-[var(--nf-danger-soft)] text-[var(--nf-danger)]",
      },
    },
    defaultVariants: {
      tone: "neutral",
    },
  },
);

export interface BadgeProps
  extends HTMLAttributes<HTMLSpanElement>,
    VariantProps<typeof badgeVariants> {}

export function Badge({ className, tone, ...props }: BadgeProps) {
  return <span className={cn(badgeVariants({ tone }), className)} {...props} />;
}
