import { cn } from "@/utils/cn";

export interface TabItem<T extends string> {
  id: T;
  label: string;
}

export interface TabsProps<T extends string> {
  items: readonly TabItem<T>[];
  value: T;
  onChange: (value: T) => void;
  label: string;
}

export function Tabs<T extends string>({ items, value, onChange, label }: TabsProps<T>) {
  return (
    <div
      role="tablist"
      aria-label={label}
      className="inline-flex items-center gap-1 rounded-[var(--nf-radius-md)] border border-[var(--nf-border-subtle)] bg-[var(--nf-surface-muted)] p-1"
    >
      {items.map((item) => {
        const active = item.id === value;
        return (
          <button
            key={item.id}
            type="button"
            role="tab"
            aria-selected={active}
            onClick={() => onChange(item.id)}
            className={cn(
              "rounded-[var(--nf-radius-sm)] px-3 py-1.5 text-[13px] font-medium transition-all duration-[var(--nf-duration-fast)] cursor-pointer",
              active
                ? "bg-[var(--nf-surface)] text-[var(--nf-text)] shadow-[var(--nf-shadow-xs)]"
                : "text-[var(--nf-text-secondary)] hover:text-[var(--nf-text)]",
            )}
          >
            {item.label}
          </button>
        );
      })}
    </div>
  );
}
