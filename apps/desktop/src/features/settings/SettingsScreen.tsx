import { Moon, Sun } from "lucide-react";
import { useSettingsStore } from "@/stores/settingsStore";
import { Button, Switch } from "@/components/ui";

export function SettingsScreen() {
  const theme = useSettingsStore((s) => s.theme);
  const setTheme = useSettingsStore((s) => s.setTheme);
  const backendSettings = useSettingsStore((s) => s.backendSettings);

  return (
    <div className="flex flex-col gap-5">
      <section className="rounded-[var(--nf-radius-lg)] border border-[var(--nf-border)] bg-[var(--nf-surface)] p-5 shadow-[var(--nf-shadow-xs)]">
        <h2 className="text-[17px] font-semibold text-[var(--nf-text)]">Appearance</h2>
        <p className="mt-1 text-[13px] text-[var(--nf-text-muted)]">
          Choose how NexFuse looks on this device. Your preference is saved locally.
        </p>
        <div className="mt-4 flex flex-wrap items-center gap-2.5">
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

      <section className="rounded-[var(--nf-radius-lg)] border border-[var(--nf-border)] bg-[var(--nf-surface)] p-5 shadow-[var(--nf-shadow-xs)]">
        <h2 className="text-[17px] font-semibold text-[var(--nf-text)]">
          Transfer defaults
        </h2>
        <p className="mt-1 text-[13px] text-[var(--nf-text-muted)]">
          Editing saved defaults is currently unavailable in this preview.
        </p>
        <dl className="mt-4 grid grid-cols-1 gap-4 text-[14px] sm:grid-cols-2">
          <div>
            <dt className="text-[12px] text-[var(--nf-text-muted)]">Device name</dt>
            <dd className="font-medium">{backendSettings?.device_display_name ?? "—"}</dd>
          </div>
          <div>
            <dt className="text-[12px] text-[var(--nf-text-muted)]">Local port</dt>
            <dd className="font-mono-data font-medium">
              {backendSettings?.listen_port ?? "—"}
            </dd>
          </div>
          <div>
            <dt className="text-[12px] text-[var(--nf-text-muted)]">Default transfer mode</dt>
            <dd className="font-medium">{backendSettings?.default_mode ?? "—"}</dd>
          </div>
          <div className="flex items-center justify-between gap-3">
            <div>
              <dt className="text-[12px] text-[var(--nf-text-muted)]">Metered connections</dt>
              <dd className="text-[13px] text-[var(--nf-text-secondary)]">
                Ask before using mobile or metered links
              </dd>
            </div>
            <Switch
              checked={!backendSettings?.allow_metered_by_default}
              onCheckedChange={() => {}}
              label="Require consent for metered connections"
              disabled
            />
          </div>
        </dl>
      </section>
    </div>
  );
}
