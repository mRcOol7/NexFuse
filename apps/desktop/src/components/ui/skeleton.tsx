import { cn } from "@/utils/cn";

export interface SkeletonProps {
  className?: string;
}

export function Skeleton({ className }: SkeletonProps) {
  return (
    <div
      aria-hidden="true"
      className={cn("nf-skeleton rounded-[var(--nf-radius-sm)] h-4 w-full", className)}
    />
  );
}
