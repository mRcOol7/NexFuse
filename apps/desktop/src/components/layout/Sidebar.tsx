import {
  Activity,
  ArrowDownToLine,
  ArrowUpFromLine,
  History,
  Laptop,
  LayoutDashboard,
  Network,
  PanelLeftClose,
  PanelLeftOpen,
  Settings,
  Stethoscope,
} from "lucide-react";
import type { LucideIcon } from "lucide-react";
import { NAV_GROUPS, NAV_ROUTES, type NavRouteId } from "@/constants/navigation";
import { useAppStore } from "@/stores/appStore";
import { useSettingsStore } from "@/stores/settingsStore";
import { cn } from "@/utils/cn";
import { Button } from "@/components/ui/button";
import { Tooltip } from "@/components/ui/tooltip";
import { NexFuseLogo } from "@/components/common/NexFuseLogo";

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
  const theme = useSettingsStore((s) => s.theme);

  const settingsRoute = NAV_ROUTES.find((r) => r.id === "settings");

  return (
    <aside
      aria-label="Primary navigation"
      style={{
        width: collapsed
          ? "var(--nf-sidebar-collapsed-width)"
          : "var(--nf-sidebar-width)",
      }}
      className="flex h-full shrink-0 flex-col border-r border-[var(--nf-border)] bg-[var(--nf-surface)] transition-[width] duration-[var(--nf-duration-normal)] ease-[var(--nf-ease)]"
    >
      <div className="flex h-[var(--nf-header-height)] items-center border-b border-[var(--nf-border-subtle)] px-4">
        <div className={cn("flex items-center gap-3 overflow-hidden", collapsed && "mx-auto")}>
          <NexFuseLogo variant={theme === "dark" ? "dark" : "dark"} size={30} />
          {!collapsed ? (
            <div className="min-w-0">
              <p className="truncate text-[15px] font-semibold tracking-tight text-[var(--nf-text)]">
                NexFuse
              </p>
              <p className="truncate text-[12px] text-[var(--nf-text-muted)]">
                Direct local transfer
              </p>
            </div>
          ) : null}
        </div>
      </div>

      <nav className="flex flex-1 flex-col gap-4 overflow-y-auto px-2.5 py-4">
        {NAV_GROUPS.map((group) => {
          const items = NAV_ROUTES.filter(
            (r) => r.group === group.id && r.id !== "settings",
          );
          if (items.length === 0) return null;
          return (
            <div key={group.id} className="space-y-1">
              {!collapsed ? (
                <p className="px-2.5 pb-1 text-[11px] font-semibold uppercase tracking-wider text-[var(--nf-text-muted)]">
                  {group.label}
                </p>
              ) : (
                <div className="mx-2 my-1 h-px bg-[var(--nf-border-subtle)]" aria-hidden="true" />
              )}
              {items.map((route) => {
                const Icon = ROUTE_ICONS[route.id];
                const isActive = activeRoute === route.id;
                const button = (
                  <button
                    type="button"
                    onClick={() => setActiveRoute(route.id)}
                    aria-label={route.label}
                    aria-current={isActive ? "page" : undefined}
                    className={cn(
                      "relative flex h-9 w-full items-center gap-2.5 rounded-[var(--nf-radius-sm)] px-2.5 text-[14px] font-medium transition-colors duration-[var(--nf-duration-fast)] cursor-pointer",
                      collapsed ? "justify-center px-0" : "justify-start",
                      isActive
                        ? "bg-[var(--nf-accent-soft)] text-[var(--nf-accent-text)]"
                        : "text-[var(--nf-text-secondary)] hover:bg-[var(--nf-surface-hover)] hover:text-[var(--nf-text)]",
                    )}
                  >
                    {isActive ? (
                      <span
                        aria-hidden="true"
                        className="absolute left-0 top-1.5 bottom-1.5 w-0.5 rounded-full bg-[var(--nf-accent)]"
                      />
                    ) : null}
                    <Icon className="h-[18px] w-[18px] shrink-0" aria-hidden="true" />
                    {!collapsed ? <span className="truncate">{route.label}</span> : null}
                  </button>
                );

                return (
                  <Tooltip
                    key={route.id}
                    content={route.label}
                    side="right"
                    disabled={!collapsed}
                  >
                    {button}
                  </Tooltip>
                );
              })}
            </div>
          );
        })}
      </nav>

      <div className="flex flex-col gap-1 border-t border-[var(--nf-border-subtle)] p-2.5">
        {settingsRoute ? (
          <Tooltip content={settingsRoute.label} side="right" disabled={!collapsed}>
            <button
              type="button"
              onClick={() => setActiveRoute("settings")}
              aria-label={settingsRoute.label}
              aria-current={activeRoute === "settings" ? "page" : undefined}
              className={cn(
                "relative flex h-9 w-full items-center gap-2.5 rounded-[var(--nf-radius-sm)] px-2.5 text-[14px] font-medium transition-colors duration-[var(--nf-duration-fast)] cursor-pointer",
                collapsed ? "justify-center px-0" : "justify-start",
                activeRoute === "settings"
                  ? "bg-[var(--nf-accent-soft)] text-[var(--nf-accent-text)]"
                  : "text-[var(--nf-text-secondary)] hover:bg-[var(--nf-surface-hover)] hover:text-[var(--nf-text)]",
              )}
            >
              {activeRoute === "settings" ? (
                <span
                  aria-hidden="true"
                  className="absolute left-0 top-1.5 bottom-1.5 w-0.5 rounded-full bg-[var(--nf-accent)]"
                />
              ) : null}
              <Settings className="h-[18px] w-[18px] shrink-0" aria-hidden="true" />
              {!collapsed ? <span className="truncate">{settingsRoute.label}</span> : null}
            </button>
          </Tooltip>
        ) : null}

        <Tooltip
          content={collapsed ? "Expand sidebar" : "Collapse sidebar"}
          side="right"
          disabled={!collapsed}
        >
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
                <span>Collapse sidebar</span>
              </>
            )}
          </Button>
        </Tooltip>
      </div>
    </aside>
  );
}
