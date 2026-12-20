import { useAppStore } from "@/stores/appStore";
import { OverviewScreen } from "@/features/overview/OverviewScreen";
import { SendScreen } from "@/features/send/SendScreen";
import { ReceiveScreen } from "@/features/receive/ReceiveScreen";
import { TransfersScreen } from "@/features/transfers/TransfersScreen";
import { NetworksScreen } from "@/features/networks/NetworksScreen";
import { DevicesScreen } from "@/features/devices/DevicesScreen";
import { HistoryScreen } from "@/features/history/HistoryScreen";
import { SettingsScreen } from "@/features/settings/SettingsScreen";
import { DiagnosticsScreen } from "@/features/diagnostics/DiagnosticsScreen";

export function AppRouter() {
  const activeRoute = useAppStore((s) => s.activeRoute);

  switch (activeRoute) {
    case "overview":
      return <OverviewScreen />;
    case "send":
      return <SendScreen />;
    case "receive":
      return <ReceiveScreen />;
    case "transfers":
      return <TransfersScreen />;
    case "networks":
      return <NetworksScreen />;
    case "devices":
      return <DevicesScreen />;
    case "history":
      return <HistoryScreen />;
    case "settings":
      return <SettingsScreen />;
    case "diagnostics":
      return <DiagnosticsScreen />;
  }
}
