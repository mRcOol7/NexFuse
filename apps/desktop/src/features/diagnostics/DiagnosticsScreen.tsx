import { useAppStore } from "@/stores/appStore";
import { Badge } from "@/components/ui/badge";
import { formatBytes } from "@/utils/format";

export function DiagnosticsScreen() {
  const capabilities = useAppStore((s) => s.capabilities);
  const storage = useAppStore((s) => s.storage);
  const identity = useAppStore((s) => s.identity);

  const items = [
    {
      label: "Interface-specific socket binding",
      enabled: capabilities?.supports_interface_binding ?? false,
    },
    {
      label: "OS network adapter enumeration",
      enabled: capabilities?.supports_adapter_enumeration ?? false,
    },
    {
      label: "Native Wi-Fi scan API",
      enabled: capabilities?.supports_wifi_scan ?? false,
    },
    {
      label: "OS metered connection detection",
      enabled: capabilities?.supports_metered_detection ?? false,
    },
  ];

  return (
    <div className="flex flex-col gap-5">
      <section className="rounded-[var(--nf-radius-lg)] border border-[var(--nf-border)] bg-[var(--nf-surface)] p-5">
        <h2 className="text-sm font-semibold text-[var(--nf-text)]">
          Platform Capabilities
        </h2>
        <ul className="mt-3 divide-y divide-[var(--nf-border-subtle)] text-sm">
          {items.map((item) => (
            <li key={item.label} className="flex items-center justify-between py-2.5">
              <span className="text-[var(--nf-text-secondary)]">{item.label}</span>
              <Badge tone={item.enabled ? "success" : "warning"}>
                {item.enabled ? "Supported" : "Unavailable / Deferred"}
              </Badge>
            </li>
          ))}
        </ul>
      </section>

      <section className="rounded-[var(--nf-radius-lg)] border border-[var(--nf-border)] bg-[var(--nf-surface)] p-5">
        <h2 className="text-sm font-semibold text-[var(--nf-text)]">
          Security & Storage Snapshot
        </h2>
        <dl className="mt-3 space-y-2.5 text-sm">
          <div>
            <dt className="text-xs text-[var(--nf-text-muted)]">Identity Status</dt>
            <dd className="text-[var(--nf-text-secondary)]">
              {identity?.status_note ?? "Awaiting runtime probe."}
            </dd>
          </div>
          <div>
            <dt className="text-xs text-[var(--nf-text-muted)]">Working Volume Space</dt>
            <dd className="font-mono-data text-[var(--nf-text-secondary)]">
              {storage ? `${formatBytes(storage.available_bytes)} free at ${storage.path}` : "—"}
            </dd>
          </div>
        </dl>
      </section>
    </div>
  );
}
