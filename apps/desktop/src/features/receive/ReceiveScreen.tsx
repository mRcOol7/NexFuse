import { ArrowDownToLine } from "lucide-react";
import { EmptyState } from "@/components/common/EmptyState";

export function ReceiveScreen() {
  return (
    <EmptyState
      icon={ArrowDownToLine}
      title="Receive workflow coming in Phase 6.2"
      description="Explicit receiver approval prompts, destination folder selection, volume identity verification, and storage preflight checks will appear here."
      statusNote="IPC contracts prepared: select_destination_folder and run_storage_preflight return structured UNAVAILABLE."
    />
  );
}
