import { ArrowUpFromLine } from "lucide-react";
import { EmptyState } from "@/components/common/EmptyState";

export function SendScreen() {
  return (
    <EmptyState
      icon={ArrowUpFromLine}
      title="Send workflow coming in Phase 6.2"
      description="File and folder selection, peer picking, transfer mode controls (Smart Auto, Turbo, Eco, Failover, Manual), and multipath dispatch will connect here to the existing Rust transfer engine."
      statusNote="IPC contract prepared: start_transfer returns structured UNAVAILABLE until interactive wiring is enabled."
    />
  );
}
