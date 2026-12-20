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

export interface NavRoute {
  id: NavRouteId;
  label: string;
  description: string;
}

export const NAV_ROUTES: readonly NavRoute[] = [
  { id: "overview", label: "Overview", description: "System readiness and runtime status" },
  { id: "send", label: "Send", description: "Prepare files and folders for transfer" },
  { id: "receive", label: "Receive", description: "Incoming transfer approvals and destination" },
  { id: "transfers", label: "Transfers", description: "Active and paused transfer sessions" },
  { id: "networks", label: "Networks", description: "Local adapters and Wi-Fi visibility" },
  { id: "devices", label: "Devices", description: "Discovered and trusted LAN peers" },
  { id: "history", label: "History", description: "Persisted transfer journal records" },
  { id: "settings", label: "Settings", description: "Local preferences and appearance" },
  { id: "diagnostics", label: "Diagnostics", description: "Runtime capabilities and storage health" },
] as const;
