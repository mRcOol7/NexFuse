import { useEffect } from "react";
import { AppProviders } from "@/app/providers";
import { AppRouter } from "@/app/router";
import { AppShell } from "@/components/layout/AppShell";
import { useBackendEvents } from "@/hooks/useBackendEvents";
import { useAppStore } from "@/stores/appStore";
import { useNetworkStore } from "@/stores/networkStore";
import { useSettingsStore } from "@/stores/settingsStore";
import { useTransferStore } from "@/stores/transferStore";

export function App() {
  const loadOverview = useAppStore((s) => s.loadOverview);
  const refreshNetworks = useNetworkStore((s) => s.refresh);
  const refreshTransfers = useTransferStore((s) => s.refresh);
  const loadBackendSettings = useSettingsStore((s) => s.loadBackendSettings);

  useBackendEvents();

  useEffect(() => {
    void loadOverview();
    void refreshNetworks();
    void refreshTransfers();
    void loadBackendSettings();
  }, [loadBackendSettings, loadOverview, refreshNetworks, refreshTransfers]);

  return (
    <AppProviders>
      <AppShell>
        <AppRouter />
      </AppShell>
    </AppProviders>
  );
}

export default App;
