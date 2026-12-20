import { Activity, Laptop, Loader2, Moon, RefreshCw, Sun, Wifi, WifiOff } from "lucide-react";
import { NAV_ROUTES } from "@/constants/navigation";
import { useAppStore } from "@/stores/appStore";
import { useNetworkStore } from "@/stores/networkStore";
import { useSettingsStore } from "@/stores/settingsStore";
import { useTransferStore } from "@/stores/transferStore";
import { Badge } from "@/components/ui/badge";
import { IconButton } from "@/components/ui/button";

export function Header() {
  const activeRoute = useAppStore((s) => s.activeRoute);
  const identity = useAppStore((s) => s.identity);
  const appLoading = useAppStore((s) => s.loading);
  const lastError = useAppStore((s) => s.lastError);
  const loadOverview = useAppStore((s) => s.loadOverview);
  const adapters = useNetworkStore((s) => s.adapters);
  const netLoading = useNetworkStore((s) => s.loading);
  const netError = useNetworkStore((s) => s.error);
  const refreshNetworks = useNetworkStore((s) => s.refresh);
  const activeTransfers = useTransferStore((s) => s.active);
  const refreshTransfers = useTransferStore((s) => s.refresh);
  const theme = useSettingsStore((s) => s.theme);
  const toggleTheme = useSettingsStore((s) => s.toggleTheme);

  const routeMeta = NAV_ROUTES.find((r) => r.id === activeRoute) ?? NAV_ROUTES[0];
  const upAdapters = adapters.filter((a) => a.is_up && a.kind !== "Loopback");
  const isLoading = appLoading || netLoading;
  const serviceUnavailable = Boolean(lastError || netError);

  const handleRefresh = () => {
    void loadOverview();
    void refreshNetworks();
    void refreshTransfers();
  };

  return (
    <header className="flex h-[var(--nf-header-height)] shrink-0 items-center justify-between gap-4 border-b border-[var(--nf-border)] bg-[var(--nf-surface)] px-6">
      <div className="min-w-0">
        <h1 className="truncate text-[24px] leading-tight font-semibold text-[var(--nf-text)]">
          {routeMeta?.label}
        </h1>
        <p className="truncate text-[13px] text-[var(--nf-text-muted)]">
          {routeMeta?.description}
        </p>
      </div>

      <div className="flex shrink-0 items-center gap-2">
        <Badge tone="neutral" title="This device">
          <Laptop className="h-3.5 w-3.5" aria-hidden="true" />
          <span className="max-w-[130px] truncate">
            {identity?.display_name ?? "This device"}
          </span>
        </Badge>

        {isLoading ? (
          <Badge tone="accent" title="Checking local network status">
            <Loader2 className="h-3.5 w-3.5 animate-spin" aria-hidden="true" />
            <span>Checking…</span>
          </Badge>
        ) : serviceUnavailable ? (
          <Badge tone="warning" title="Desktop service is unavailable in this window">
            <WifiOff className="h-3.5 w-3.5" aria-hidden="true" />
            <span>Unavailable</span>
          </Badge>
        ) : upAdapters.length > 0 ? (
          <Badge tone="success" title="Active local network connections">
            <Wifi className="h-3.5 w-3.5" aria-hidden="true" />
            <span>{upAdapters.length} connected</span>
          </Badge>
        ) : (
          <Badge tone="neutral" title="No active local network connections detected">
            <WifiOff className="h-3.5 w-3.5" aria-hidden="true" />
            <span>Disconnected</span>
          </Badge>
        )}

        <Badge
          tone={activeTransfers.length > 0 ? "accent" : "neutral"}
          title="Current transfer activity"
        >
          <Activity className="h-3.5 w-3.5" aria-hidden="true" />
          <span>{activeTransfers.length > 0 ? `${activeTransfers.length} active` : "Idle"}</span>
        </Badge>

        <IconButton
          label="Refresh status"
          onClick={handleRefresh}
          disabled={isLoading}
        >
          <RefreshCw className="h-4 w-4" aria-hidden="true" />
        </IconButton>

        <IconButton
          label={`Switch to ${theme === "light" ? "dark" : "light"} theme`}
          onClick={toggleTheme}
        >
          {theme === "light" ? (
            <Moon className="h-4 w-4" aria-hidden="true" />
          ) : (
            <Sun className="h-4 w-4" aria-hidden="true" />
          )}
        </IconButton>
      </div>
    </header>
  );
}
