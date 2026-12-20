import { cva, type VariantProps } from "class-variance-authority";
import type { ButtonHTMLAttributes } from "react";
import { cn } from "@/utils/cn";

const buttonVariants = cva(
  "inline-flex items-center justify-center gap-2 rounded-[var(--nf-radius-sm)] font-medium transition-all duration-[var(--nf-duration-fast)] ease-[var(--nf-ease)] active:scale-[0.98] disabled:pointer-events-none disabled:opacity-50 cursor-pointer select-none whitespace-nowrap",
  {
    variants: {
      variant: {
        primary:
          "bg-[var(--nf-accent)] text-white shadow-[var(--nf-shadow-xs)] hover:bg-[var(--nf-accent-hover)]",
        secondary:
          "bg-[var(--nf-surface)] text-[var(--nf-text)] border border-[var(--nf-border)] shadow-[var(--nf-shadow-xs)] hover:bg-[var(--nf-surface-hover)] hover:border-[var(--nf-border-strong)]",
        destructive:
          "bg-[var(--nf-danger)] text-white shadow-[var(--nf-shadow-xs)] hover:bg-[var(--nf-danger-hover)]",
        ghost:
          "text-[var(--nf-text-secondary)] hover:bg-[var(--nf-surface-hover)] hover:text-[var(--nf-text)]",
      },
      size: {
        sm: "h-8 px-3 text-[13px]",
        md: "h-9 px-4 text-[14px]",
        lg: "h-10 px-5 text-[14px]",
        icon: "h-8 w-8 p-0",
      },
    },
    defaultVariants: {
      variant: "secondary",
      size: "md",
    },
  },
);

export interface ButtonProps
  extends ButtonHTMLAttributes<HTMLButtonElement>,
    VariantProps<typeof buttonVariants> {}

export function Button({ className, variant, size, type = "button", ...props }: ButtonProps) {
  return (
    <button
      type={type}
      className={cn(buttonVariants({ variant, size }), className)}
      {...props}
    />
  );
}

export interface IconButtonProps extends Omit<ButtonProps, "size"> {
  label: string;
}

export function IconButton({ label, className, variant = "ghost", ...props }: IconButtonProps) {
  return (
    <Button
      variant={variant}
      size="icon"
      aria-label={label}
      title={label}
      className={cn("shrink-0", className)}
      {...props}
    />
  );
}
