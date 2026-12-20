import { HardDrive, Network, RefreshCw, ShieldCheck } from "lucide-react";
import { useAppStore } from "@/stores/appStore";
import { useNetworkStore } from "@/stores/networkStore";
import { useTransferStore } from "@/stores/transferStore";
import { Button } from "@/components/ui/button";
import { Badge } from "@/components/ui/badge";
import { ErrorBanner } from "@/components/feedback/ErrorBanner";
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
      <div className="flex items-center justify-between">
        <div>
          <h2 className="text-sm font-semibold text-[var(--nf-text)]">
            Desktop Foundation Status
          </h2>
          <p className="text-xs text-[var(--nf-text-muted)]">
            Read-only runtime information queried directly from the shared Rust backend.
          </p>
        </div>
        <Button size="sm" onClick={handleRefresh} disabled={loading}>
          <RefreshCw className="h-3.5 w-3.5" aria-hidden="true" />
          Refresh
        </Button>
      </div>

      {lastError ? <ErrorBanner error={lastError} /> : null}

      <div className="grid grid-cols-1 gap-4 md:grid-cols-3">
        <div className="rounded-[var(--nf-radius-lg)] border border-[var(--nf-border)] bg-[var(--nf-surface)] p-4">
          <div className="flex items-center gap-2 text-xs font-medium text-[var(--nf-text-muted)]">
            <ShieldCheck className="h-4 w-4" aria-hidden="true" />
            Local Identity
          </div>
          <p className="mt-2 font-mono-data text-sm font-semibold text-[var(--nf-text)]">
            {shortenFingerprint(identity?.fingerprint_sha256 ?? null)}
          </p>
          <p className="mt-1 text-xs text-[var(--nf-text-secondary)]">
            {identity?.key_protected_at_rest
              ? "Windows DPAPI protection available"
              : "Identity not yet initialized"}
          </p>
        </div>

        <div className="rounded-[var(--nf-radius-lg)] border border-[var(--nf-border)] bg-[var(--nf-surface)] p-4">
          <div className="flex items-center gap-2 text-xs font-medium text-[var(--nf-text-muted)]">
            <Network className="h-4 w-4" aria-hidden="true" />
            Active Network Links
          </div>
          <p className="mt-2 font-mono-data text-sm font-semibold text-[var(--nf-text)]">
            {upLinks.length} up / {adapters.length} detected
          </p>
          <p className="mt-1 text-xs text-[var(--nf-text-secondary)]">
            {activeTransfers.length} active or paused transfer(s)
          </p>
        </div>

        <div className="rounded-[var(--nf-radius-lg)] border border-[var(--nf-border)] bg-[var(--nf-surface)] p-4">
          <div className="flex items-center gap-2 text-xs font-medium text-[var(--nf-text-muted)]">
            <HardDrive className="h-4 w-4" aria-hidden="true" />
            Available Storage
          </div>
          <p className="mt-2 font-mono-data text-sm font-semibold text-[var(--nf-text)]">
            {storage ? formatBytes(storage.available_bytes) : "—"}
          </p>
          <p className="mt-1 truncate text-xs text-[var(--nf-text-secondary)]">
            {storage?.path ?? "Awaiting runtime probe"}
          </p>
        </div>
      </div>

      <section className="rounded-[var(--nf-radius-lg)] border border-[var(--nf-border)] bg-[var(--nf-surface)] p-5">
        <div className="flex items-center justify-between gap-3">
          <h3 className="text-sm font-semibold text-[var(--nf-text)]">
            Engine Baseline Parameters
          </h3>
          <Badge tone="accent">
            {appInfo ? `v${appInfo.version} · proto v${appInfo.protocol_version}` : "Offline shell"}
          </Badge>
        </div>
        <dl className="mt-4 grid grid-cols-2 gap-x-6 gap-y-3 text-sm sm:grid-cols-3">
          <div>
            <dt className="text-xs text-[var(--nf-text-muted)]">Default Port</dt>
            <dd className="font-mono-data font-medium">{appInfo?.default_port ?? "—"}</dd>
          </div>
          <div>
            <dt className="text-xs text-[var(--nf-text-muted)]">Logical Chunk</dt>
            <dd className="font-mono-data font-medium">
              {appInfo ? formatBytes(appInfo.default_chunk_size_bytes) : "—"}
            </dd>
          </div>
          <div>
            <dt className="text-xs text-[var(--nf-text-muted)]">Small-File Threshold</dt>
            <dd className="font-mono-data font-medium">
              {appInfo ? formatBytes(appInfo.small_file_threshold_bytes) : "—"}
            </dd>
          </div>
          <div>
            <dt className="text-xs text-[var(--nf-text-muted)]">Max Batch Payload</dt>
            <dd className="font-mono-data font-medium">
              {appInfo ? formatBytes(appInfo.max_batch_payload_bytes) : "—"}
            </dd>
          </div>
          <div>
            <dt className="text-xs text-[var(--nf-text-muted)]">Global Buffer Budget</dt>
            <dd className="font-mono-data font-medium">
              {appInfo ? formatBytes(appInfo.global_buffer_budget_bytes) : "—"}
            </dd>
          </div>
          <div>
            <dt className="text-xs text-[var(--nf-text-muted)]">Platform</dt>
            <dd className="font-mono-data font-medium">
              {appInfo ? `${appInfo.os_name} (${appInfo.arch})` : "—"}
            </dd>
          </div>
        </dl>
      </section>
    </div>
  );
}
