import { HardDrive, Network, RefreshCw, ShieldCheck } from "lucide-react";
import { useAppStore } from "@/stores/appStore";
import { useNetworkStore } from "@/stores/networkStore";
import { useTransferStore } from "@/stores/transferStore";
import { Badge, Button, Skeleton, StorageMeter } from "@/components/ui";
import { AlertBanner } from "@/components/feedback/AlertBanner";
import { formatBytes, shortenFingerprint } from "@/utils/format";

export function OverviewScreen() {
  const appInfo = useAppStore((s) => s.appInfo);
  const identity = useAppStore((s) => s.identity);
  const storage = useAppStore((s) => s.storage);
  const loading = useAppStore((s) => s.loading);
  const lastError = useAppStore((s) => s.lastError);
  const loadOverview = useAppStore((s) => s.loadOverview);
  const adapters = useNetworkStore((s) => s.adapters);
  const refreshNetworks = useNetworkStore((s) => s.refresh);
  const activeTransfers = useTransferStore((s) => s.active);
  const refreshTransfers = useTransferStore((s) => s.refresh);

  const upLinks = adapters.filter((a) => a.is_up && a.kind !== "Loopback");

  const handleRefresh = () => {
    void loadOverview();
    void refreshNetworks();
    void refreshTransfers();
  };

  return (
    <div className="flex flex-col gap-5">
      <div className="flex items-center justify-between gap-3">
        <div>
          <h2 className="text-[17px] font-semibold text-[var(--nf-text)]">
            Device readiness
          </h2>
          <p className="text-[13px] text-[var(--nf-text-muted)]">
            Live local status from your device without requiring an internet connection.
          </p>
        </div>
        <Button size="sm" onClick={handleRefresh} disabled={loading}>
          <RefreshCw className="h-3.5 w-3.5" aria-hidden="true" />
          Refresh
        </Button>
      </div>

      {lastError ? (
        <AlertBanner
          tone="warning"
          title="Desktop service unavailable"
          description="Open NexFuse as a desktop app to view live network connections, device identity, and available storage."
          actionLabel="Retry"
          onAction={handleRefresh}
        />
      ) : null}

      <div className="grid grid-cols-1 gap-4 md:grid-cols-3">
        <div className="rounded-[var(--nf-radius-lg)] border border-[var(--nf-border)] bg-[var(--nf-surface)] p-5 shadow-[var(--nf-shadow-xs)]">
          <div className="flex items-center gap-2 text-[13px] font-medium text-[var(--nf-text-muted)]">
            <ShieldCheck className="h-4 w-4 text-[var(--nf-accent)]" aria-hidden="true" />
            Device identity
          </div>
          {loading ? (
            <Skeleton className="mt-3 h-5 w-3/4" />
          ) : (
            <p className="mt-2.5 font-mono-data text-[15px] font-semibold text-[var(--nf-text)]">
              {shortenFingerprint(identity?.fingerprint_sha256 ?? null)}
            </p>
          )}
          <p className="mt-1 text-[12px] text-[var(--nf-text-secondary)]">
            {identity?.identity_initialized
              ? identity.key_protected_at_rest
                ? "Protected by Windows security"
                : "Initialized locally"
              : "Created automatically when you pair a device"}
          </p>
        </div>

        <div className="rounded-[var(--nf-radius-lg)] border border-[var(--nf-border)] bg-[var(--nf-surface)] p-5 shadow-[var(--nf-shadow-xs)]">
          <div className="flex items-center gap-2 text-[13px] font-medium text-[var(--nf-text-muted)]">
            <Network className="h-4 w-4 text-[var(--nf-accent-cyan)]" aria-hidden="true" />
            Network connections
          </div>
          {loading ? (
            <Skeleton className="mt-3 h-5 w-2/3" />
          ) : (
            <p className="mt-2.5 text-[15px] font-semibold text-[var(--nf-text)]">
              {upLinks.length} connected · {adapters.length} available
            </p>
          )}
          <p className="mt-1 text-[12px] text-[var(--nf-text-secondary)]">
            {activeTransfers.length > 0
              ? `${activeTransfers.length} active transfer(s)`
              : "Ready when you are"}
          </p>
        </div>

        <div className="rounded-[var(--nf-radius-lg)] border border-[var(--nf-border)] bg-[var(--nf-surface)] p-5 shadow-[var(--nf-shadow-xs)]">
          <div className="flex items-center gap-2 text-[13px] font-medium text-[var(--nf-text-muted)]">
            <HardDrive className="h-4 w-4 text-[var(--nf-success)]" aria-hidden="true" />
            Available storage
          </div>
          {loading ? (
            <Skeleton className="mt-3 h-5 w-1/2" />
          ) : (
            <p className="mt-2.5 font-mono-data text-[15px] font-semibold text-[var(--nf-text)]">
              {storage ? formatBytes(storage.available_bytes) : "—"}
            </p>
          )}
          <p className="mt-1 truncate text-[12px] text-[var(--nf-text-secondary)]">
            {storage?.path ?? "Waiting for local disk check"}
          </p>
        </div>
      </div>

      {storage ? (
        <StorageMeter label={`Free space on ${storage.path}`} availableBytes={storage.available_bytes} />
      ) : null}

      <section className="rounded-[var(--nf-radius-lg)] border border-[var(--nf-border)] bg-[var(--nf-surface)] p-5 shadow-[var(--nf-shadow-xs)]">
        <div className="flex items-center justify-between gap-3">
          <h3 className="text-[16px] font-semibold text-[var(--nf-text)]">
            Transfer configuration
          </h3>
          <Badge tone={appInfo ? "accent" : "neutral"}>
            {appInfo ? `Version ${appInfo.version}` : "Offline preview"}
          </Badge>
        </div>
        <dl className="mt-4 grid grid-cols-2 gap-x-6 gap-y-4 text-[14px] sm:grid-cols-3">
          <div>
            <dt className="text-[12px] text-[var(--nf-text-muted)]">Transfer chunk size</dt>
            <dd className="font-mono-data font-medium">
              {appInfo ? formatBytes(appInfo.default_chunk_size_bytes) : "—"}
            </dd>
          </div>
          <div>
            <dt className="text-[12px] text-[var(--nf-text-muted)]">Small-file batch limit</dt>
            <dd className="font-mono-data font-medium">
              {appInfo ? formatBytes(appInfo.max_batch_payload_bytes) : "—"}
            </dd>
          </div>
          <div>
            <dt className="text-[12px] text-[var(--nf-text-muted)]">Memory buffer budget</dt>
            <dd className="font-mono-data font-medium">
              {appInfo ? formatBytes(appInfo.global_buffer_budget_bytes) : "—"}
            </dd>
          </div>
        </dl>
      </section>
    </div>
  );
}
