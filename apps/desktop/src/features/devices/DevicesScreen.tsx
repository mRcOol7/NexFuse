import { Laptop } from "lucide-react";
import { useDeviceStore } from "@/stores/deviceStore";
import { EmptyState } from "@/components/common/EmptyState";

export function DevicesScreen() {
  const discovered = useDeviceStore((s) => s.discovered);

  if (discovered.length === 0) {
    return (
      <EmptyState
        icon={Laptop}
        title="No nearby devices discovered"
        description="Local UDP multicast discovery and trusted device pairing will be wired in Phase 6.2 after SAS commit-reveal protocol hardening."
        statusNote="IPC contracts prepared: start_device_discovery and start_device_pairing return structured UNAVAILABLE."
      />
    );
  }

  return (
    <div className="overflow-hidden rounded-[var(--nf-radius-lg)] border border-[var(--nf-border)] bg-[var(--nf-surface)]">
      <ul className="divide-y divide-[var(--nf-border-subtle)]">
        {discovered.map((device) => (
          <li
            key={device.device_id}
            className="flex items-center justify-between px-4 py-3 text-sm"
          >
            <div>
              <p className="font-medium text-[var(--nf-text)]">{device.display_name}</p>
              <p className="text-xs text-[var(--nf-text-muted)]">{device.os}</p>
            </div>
            <span className="font-mono-data text-xs text-[var(--nf-text-secondary)]">
              {device.address}:{device.port}
            </span>
          </li>
        ))}
      </ul>
    </div>
  );
}
