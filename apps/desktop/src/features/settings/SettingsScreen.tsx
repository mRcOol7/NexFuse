import { Moon, Sun } from "lucide-react";
import { useSettingsStore } from "@/stores/settingsStore";
import { Button } from "@/components/ui/button";

export function SettingsScreen() {
  const theme = useSettingsStore((s) => s.theme);
  const setTheme = useSettingsStore((s) => s.setTheme);
  const backendSettings = useSettingsStore((s) => s.backendSettings);

  return (
    <div className="flex flex-col gap-5">
      <section className="rounded-[var(--nf-radius-lg)] border border-[var(--nf-border)] bg-[var(--nf-surface)] p-5">
        <h2 className="text-sm font-semibold text-[var(--nf-text)]">Appearance</h2>
        <p className="mt-1 text-xs text-[var(--nf-text-muted)]">
          Theme preference is stored locally and works completely offline.
        </p>
        <div className="mt-4 flex items-center gap-2.5">
          <Button
            variant={theme === "light" ? "primary" : "secondary"}
            size="sm"
            onClick={() => setTheme("light")}
          >
            <Sun className="h-3.5 w-3.5" aria-hidden="true" />
            Light
          </Button>
          <Button
            variant={theme === "dark" ? "primary" : "secondary"}
            size="sm"
            onClick={() => setTheme("dark")}
          >
            <Moon className="h-3.5 w-3.5" aria-hidden="true" />
            Dark
          </Button>
        </div>
      </section>

      <section className="rounded-[var(--nf-radius-lg)] border border-[var(--nf-border)] bg-[var(--nf-surface)] p-5">
        <h2 className="text-sm font-semibold text-[var(--nf-text)]">
          Backend Defaults (Read-Only)
        </h2>
        <dl className="mt-3 grid grid-cols-1 gap-3 text-sm sm:grid-cols-2">
          <div>
            <dt className="text-xs text-[var(--nf-text-muted)]">Device Name</dt>
            <dd className="font-medium">{backendSettings?.device_display_name ?? "—"}</dd>
          </div>
          <div>
            <dt className="text-xs text-[var(--nf-text-muted)]">Listen Port</dt>
            <dd className="font-mono-data font-medium">
              {backendSettings?.listen_port ?? "—"}
            </dd>
          </div>
          <div>
            <dt className="text-xs text-[var(--nf-text-muted)]">Default Transfer Mode</dt>
            <dd className="font-medium">{backendSettings?.default_mode ?? "—"}</dd>
          </div>
          <div>
            <dt className="text-xs text-[var(--nf-text-muted)]">Metered Consent</dt>
            <dd className="font-medium">
              {backendSettings
                ? backendSettings.allow_metered_by_default
                  ? "Allowed by default"
                  : "Requires explicit consent"
                : "—"}
            </dd>
          </div>
        </dl>
      </section>
    </div>
  );
}
