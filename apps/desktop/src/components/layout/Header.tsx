import { Activity, Laptop, Moon, Sun, Wifi, WifiOff } from "lucide-react";
import { NAV_ROUTES } from "@/constants/navigation";
import { useAppStore } from "@/stores/appStore";
import { useNetworkStore } from "@/stores/networkStore";
import { useSettingsStore } from "@/stores/settingsStore";
import { useTransferStore } from "@/stores/transferStore";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";

export function Header() {
  const activeRoute = useAppStore((s) => s.activeRoute);
  const identity = useAppStore((s) => s.identity);
  const adapters = useNetworkStore((s) => s.adapters);
  const activeTransfers = useTransferStore((s) => s.active);
  const theme = useSettingsStore((s) => s.theme);
  const toggleTheme = useSettingsStore((s) => s.toggleTheme);

  const routeMeta = NAV_ROUTES.find((r) => r.id === activeRoute) ?? NAV_ROUTES[0];
  const upAdapters = adapters.filter((a) => a.is_up && a.kind !== "Loopback");

  return (
    <header className="flex h-[var(--nf-header-height)] shrink-0 items-center justify-between border-b border-[var(--nf-border)] bg-[var(--nf-surface)] px-5">
      <div className="min-w-0">
        <h1 className="truncate text-base font-semibold text-[var(--nf-text)]">
          {routeMeta?.label}
        </h1>
        <p className="truncate text-xs text-[var(--nf-text-muted)]">
          {routeMeta?.description}
        </p>
      </div>

      <div className="flex items-center gap-2.5">
        <Badge tone="neutral" title="Local device identity">
          <Laptop className="h-3.5 w-3.5" aria-hidden="true" />
          <span className="max-w-[140px] truncate">
            {identity?.display_name ?? "NexFuse Device"}
          </span>
        </Badge>

        <Badge
          tone={upAdapters.length > 0 ? "success" : "warning"}
          title="Non-loopback active network interfaces"
        >
          {upAdapters.length > 0 ? (
            <Wifi className="h-3.5 w-3.5" aria-hidden="true" />
          ) : (
            <WifiOff className="h-3.5 w-3.5" aria-hidden="true" />
          )}
          <span>
            {upAdapters.length > 0 ? `${upAdapters.length} link(s) up` : "No active links"}
          </span>
        </Badge>

        <Badge
          tone={activeTransfers.length > 0 ? "accent" : "neutral"}
          title="Active or paused transfers from local journal"
        >
          <Activity className="h-3.5 w-3.5" aria-hidden="true" />
          <span>
            {activeTransfers.length > 0
              ? `${activeTransfers.length} active`
              : "Idle"}
          </span>
        </Badge>

        <Button
          variant="ghost"
          size="icon"
          onClick={toggleTheme}
          aria-label={`Switch to ${theme === "light" ? "dark" : "light"} theme`}
          title={`Switch to ${theme === "light" ? "dark" : "light"} theme`}
        >
          {theme === "light" ? (
            <Moon className="h-4 w-4" aria-hidden="true" />
          ) : (
            <Sun className="h-4 w-4" aria-hidden="true" />
          )}
        </Button>
      </div>
    </header>
  );
}
