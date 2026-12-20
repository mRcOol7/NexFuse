import { AlertTriangle, HardDrive } from "lucide-react";
import { Button, StorageMeter } from "@/components/ui";
import type { NavRouteId } from "@/constants/navigation";

const LOW_STORAGE_BYTES = 10 * 1024 * 1024 * 1024; // 10 GiB warning threshold

export interface DestinationStorageCardProps {
  configuredDestination: string | null;
  availableBytes: number | null;
  unavailable: boolean;
  onNavigate: (route: NavRouteId) => void;
}

export function DestinationStorageCard({
  configuredDestination,
  availableBytes,
  unavailable,
  onNavigate,
}: DestinationStorageCardProps) {
  const isLow =
    typeof availableBytes === "number" && availableBytes < LOW_STORAGE_BYTES;

  return (
    <section
      aria-label="Destination storage"
      className="flex flex-col gap-3 rounded-[var(--nf-radius-lg)] border border-[var(--nf-border)] bg-[var(--nf-surface)] p-5 shadow-[var(--nf-shadow-xs)]"
    >
      <div className="flex items-center justify-between gap-3">
        <div className="flex items-center gap-2">
          <HardDrive className="h-4 w-4 text-[var(--nf-success)]" aria-hidden="true" />
          <h2 className="text-[16px] font-semibold text-[var(--nf-text)]">
            Destination storage
          </h2>
        </div>
        <Button variant="ghost" size="sm" onClick={() => onNavigate("receive")}>
          Manage destination
        </Button>
      </div>

      {unavailable ? (
        <p className="text-[13px] text-[var(--nf-text-secondary)]">
          Storage information is unavailable outside the desktop app.
        </p>
      ) : (
        <>
          <p className="text-[13px] text-[var(--nf-text-secondary)]">
            {configuredDestination
              ? `Saving incoming files to ${configuredDestination}`
              : "No receiving folder configured yet. You will choose a destination when receiving files."}
          </p>
          {typeof availableBytes === "number" ? (
            <StorageMeter
              label={
                configuredDestination
                  ? configuredDestination
                  : "System drive free space (destination not set)"
              }
              availableBytes={availableBytes}
              requiredBytes={isLow ? LOW_STORAGE_BYTES : undefined}
            />
          ) : null}
          {isLow ? (
            <p className="inline-flex items-center gap-1.5 text-[12px] font-medium text-[var(--nf-warning)]">
              <AlertTriangle className="h-3.5 w-3.5 shrink-0" aria-hidden="true" />
              Low available storage detected. Free up space before receiving large files.
            </p>
          ) : null}
        </>
      )}
    </section>
  );
}
