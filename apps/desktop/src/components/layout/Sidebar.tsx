import {
  Activity,
  ArrowDownToLine,
  ArrowUpFromLine,
  History,
  LayoutDashboard,
  Laptop,
  Network,
  PanelLeftClose,
  PanelLeftOpen,
  Settings,
  Stethoscope,
} from "lucide-react";
import type { LucideIcon } from "lucide-react";
import { NAV_ROUTES, type NavRouteId } from "@/constants/navigation";
import { useAppStore } from "@/stores/appStore";
import { cn } from "@/utils/cn";
import { Button } from "@/components/ui/button";

const ROUTE_ICONS: Record<NavRouteId, LucideIcon> = {
  overview: LayoutDashboard,
  send: ArrowUpFromLine,
  receive: ArrowDownToLine,
  transfers: Activity,
  networks: Network,
  devices: Laptop,
  history: History,
  settings: Settings,
  diagnostics: Stethoscope,
};

export function Sidebar() {
  const activeRoute = useAppStore((s) => s.activeRoute);
  const collapsed = useAppStore((s) => s.sidebarCollapsed);
  const setActiveRoute = useAppStore((s) => s.setActiveRoute);
  const toggleSidebar = useAppStore((s) => s.toggleSidebar);

  const primaryRoutes = NAV_ROUTES.filter((r) => r.id !== "settings");
  const settingsRoute = NAV_ROUTES.find((r) => r.id === "settings");

  return (
    <aside
      aria-label="Primary navigation"
      style={{
        width: collapsed
          ? "var(--nf-sidebar-collapsed-width)"
          : "var(--nf-sidebar-width)",
      }}
      className="flex h-full shrink-0 flex-col border-r border-[var(--nf-border)] bg-[var(--nf-surface)] transition-[width] duration-[var(--nf-duration-normal)]"
    >
      <div className="flex h-[var(--nf-header-height)] items-center justify-between border-b border-[var(--nf-border-subtle)] px-3">
        {!collapsed ? (
          <div className="flex items-center gap-2.5 overflow-hidden">
            <div className="flex h-7 w-7 shrink-0 items-center justify-center rounded-[var(--nf-radius-sm)] bg-[#0f172a] text-xs font-bold text-[#38bdf8]">
              N
            </div>
            <div className="min-w-0">
              <p className="truncate text-sm font-semibold tracking-tight text-[var(--nf-text)]">
                NexFuse
              </p>
              <p className="truncate text-[11px] text-[var(--nf-text-muted)]">
                Offline Multipath
              </p>
            </div>
          </div>
        ) : (
          <div className="mx-auto flex h-7 w-7 items-center justify-center rounded-[var(--nf-radius-sm)] bg-[#0f172a] text-xs font-bold text-[#38bdf8]">
            N
          </div>
        )}
      </div>

      <nav className="flex flex-1 flex-col gap-0.5 overflow-y-auto p-2">
        {primaryRoutes.map((route) => {
          const Icon = ROUTE_ICONS[route.id];
          const isActive = activeRoute === route.id;
          return (
            <button
              key={route.id}
              type="button"
              onClick={() => setActiveRoute(route.id)}
              title={collapsed ? route.label : undefined}
              aria-current={isActive ? "page" : undefined}
              className={cn(
                "flex h-9 w-full items-center gap-2.5 rounded-[var(--nf-radius-sm)] px-2.5 text-sm font-medium transition-colors cursor-pointer",
                collapsed ? "justify-center px-0" : "justify-start",
                isActive
                  ? "bg-[var(--nf-accent-soft)] text-[var(--nf-accent-text)]"
                  : "text-[var(--nf-text-secondary)] hover:bg-[var(--nf-surface-hover)] hover:text-[var(--nf-text)]",
              )}
            >
              <Icon className="h-4 w-4 shrink-0" aria-hidden="true" />
              {!collapsed ? <span className="truncate">{route.label}</span> : null}
            </button>
          );
        })}
      </nav>

      <div className="flex flex-col gap-1 border-t border-[var(--nf-border-subtle)] p-2">
        {settingsRoute ? (
          <button
            type="button"
            onClick={() => setActiveRoute("settings")}
            title={collapsed ? settingsRoute.label : undefined}
            aria-current={activeRoute === "settings" ? "page" : undefined}
            className={cn(
              "flex h-9 w-full items-center gap-2.5 rounded-[var(--nf-radius-sm)] px-2.5 text-sm font-medium transition-colors cursor-pointer",
              collapsed ? "justify-center px-0" : "justify-start",
              activeRoute === "settings"
                ? "bg-[var(--nf-accent-soft)] text-[var(--nf-accent-text)]"
                : "text-[var(--nf-text-secondary)] hover:bg-[var(--nf-surface-hover)] hover:text-[var(--nf-text)]",
            )}
          >
            <Settings className="h-4 w-4 shrink-0" aria-hidden="true" />
            {!collapsed ? <span className="truncate">{settingsRoute.label}</span> : null}
          </button>
        ) : null}

        <Button
          variant="ghost"
          size={collapsed ? "icon" : "sm"}
          onClick={toggleSidebar}
          aria-label={collapsed ? "Expand sidebar" : "Collapse sidebar"}
          className={cn("w-full", collapsed ? "mx-auto" : "justify-start px-2.5")}
        >
          {collapsed ? (
            <PanelLeftOpen className="h-4 w-4" aria-hidden="true" />
          ) : (
            <>
              <PanelLeftClose className="h-4 w-4" aria-hidden="true" />
              <span>Collapse</span>
            </>
          )}
        </Button>
      </div>
    </aside>
  );
}
