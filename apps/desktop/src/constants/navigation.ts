export type NavRouteId =
  | "overview"
  | "send"
  | "receive"
  | "transfers"
  | "networks"
  | "devices"
  | "history"
  | "settings"
  | "diagnostics";

export type NavGroupId = "workspace" | "connectivity" | "system";

export interface NavRoute {
  id: NavRouteId;
  label: string;
  description: string;
  group: NavGroupId;
}

export const NAV_GROUPS: readonly { id: NavGroupId; label: string }[] = [
  { id: "workspace", label: "Workspace" },
  { id: "connectivity", label: "Connections" },
  { id: "system", label: "System" },
] as const;

export const NAV_ROUTES: readonly NavRoute[] = [
  {
    id: "overview",
    label: "Overview",
    description: "Your device readiness and transfer summary",
    group: "workspace",
  },
  {
    id: "send",
    label: "Send",
    description: "Choose files and folders to share over your local network",
    group: "workspace",
  },
  {
    id: "receive",
    label: "Receive",
    description: "Review incoming files and choose where to save them",
    group: "workspace",
  },
  {
    id: "transfers",
    label: "Transfers",
    description: "Monitor active and paused file transfers",
    group: "workspace",
  },
  {
    id: "networks",
    label: "Networks",
    description: "View available Ethernet and Wi-Fi connections",
    group: "connectivity",
  },
  {
    id: "devices",
    label: "Devices",
    description: "Manage nearby and trusted local devices",
    group: "connectivity",
  },
  {
    id: "history",
    label: "History",
    description: "Browse previously completed and interrupted transfers",
    group: "system",
  },
  {
    id: "diagnostics",
    label: "Diagnostics",
    description: "System capabilities, storage health, and technical details",
    group: "system",
  },
  {
    id: "settings",
    label: "Settings",
    description: "Appearance and local application preferences",
    group: "system",
  },
] as const;
