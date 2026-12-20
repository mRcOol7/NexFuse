import { useAppStore } from "@/stores/appStore";
import { Badge } from "@/components/ui";
import { formatBytes } from "@/utils/format";

export function DiagnosticsScreen() {
  const appInfo = useAppStore((s) => s.appInfo);
  const capabilities = useAppStore((s) => s.capabilities);
  const storage = useAppStore((s) => s.storage);
  const identity = useAppStore((s) => s.identity);
  const lastError = useAppStore((s) => s.lastError);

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
      label: "Native Wi-Fi scan API (wlanapi.dll)",
      enabled: capabilities?.supports_wifi_scan ?? false,
    },
    {
      label: "OS metered connection detection",
      enabled: capabilities?.supports_metered_detection ?? false,
    },
  ];

  return (
    <div className="flex flex-col gap-5">
      <section className="rounded-[var(--nf-radius-lg)] border border-[var(--nf-border)] bg-[var(--nf-surface)] p-5 shadow-[var(--nf-shadow-xs)]">
        <h2 className="text-[17px] font-semibold text-[var(--nf-text)]">
          Platform capabilities
        </h2>
        <ul className="mt-3 divide-y divide-[var(--nf-border-subtle)] text-[14px]">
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

      <section className="rounded-[var(--nf-radius-lg)] border border-[var(--nf-border)] bg-[var(--nf-surface)] p-5 shadow-[var(--nf-shadow-xs)]">
        <h2 className="text-[17px] font-semibold text-[var(--nf-text)]">
          Technical details
        </h2>
        <dl className="mt-3 grid grid-cols-1 gap-3 text-[13px] sm:grid-cols-2">
          <div>
            <dt className="text-[12px] text-[var(--nf-text-muted)]">Protocol version</dt>
            <dd className="font-mono-data text-[var(--nf-text-secondary)]">
              {appInfo ? `v${appInfo.protocol_version} (port ${appInfo.default_port})` : "—"}
            </dd>
          </div>
          <div>
            <dt className="text-[12px] text-[var(--nf-text-muted)]">Platform</dt>
            <dd className="font-mono-data text-[var(--nf-text-secondary)]">
              {appInfo ? `${appInfo.os_name} (${appInfo.arch})` : "—"}
            </dd>
          </div>
          <div>
            <dt className="text-[12px] text-[var(--nf-text-muted)]">Identity status</dt>
            <dd className="text-[var(--nf-text-secondary)]">
              {identity?.status_note ?? "Awaiting runtime probe."}
            </dd>
          </div>
          <div>
            <dt className="text-[12px] text-[var(--nf-text-muted)]">Working volume space</dt>
            <dd className="font-mono-data text-[var(--nf-text-secondary)]">
              {storage ? `${formatBytes(storage.available_bytes)} free at ${storage.path}` : "—"}
            </dd>
          </div>
          {lastError ? (
            <div className="sm:col-span-2">
              <dt className="text-[12px] text-[var(--nf-text-muted)]">Last IPC diagnostic</dt>
              <dd className="font-mono-data text-[var(--nf-warning)]">
                {lastError.code}: {lastError.message}
              </dd>
            </div>
          ) : null}
        </dl>
      </section>
    </div>
  );
}
