import { Laptop } from "lucide-react";
import { useDeviceStore } from "@/stores/deviceStore";
import { EmptyState } from "@/components/common/EmptyState";
import { DeviceCard } from "@/components/common/cards";
import { Button } from "@/components/ui";

export function DevicesScreen() {
  const discovered = useDeviceStore((s) => s.discovered);

  if (discovered.length === 0) {
    return (
      <EmptyState
        icon={Laptop}
        title="No nearby devices found"
        description="Nearby computers running NexFuse on your local network will appear here once device discovery and secure pairing are turned on."
        note="Automatic discovery and pairing are currently unavailable in this preview."
        action={
          <Button variant="secondary" size="sm" disabled>
            Scan for devices
          </Button>
        }
      />
    );
  }

  return (
    <div className="grid grid-cols-1 gap-3">
      {discovered.map((device) => (
        <DeviceCard
          key={device.device_id}
          name={device.display_name}
          os={device.os}
          address={`${device.address}:${device.port}`}
        />
      ))}
    </div>
  );
}
