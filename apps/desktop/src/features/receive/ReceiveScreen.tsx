import { ArrowDownToLine } from "lucide-react";
import { EmptyState } from "@/components/common/EmptyState";
import { Button } from "@/components/ui";

export function ReceiveScreen() {
  return (
    <EmptyState
      icon={ArrowDownToLine}
      title="Waiting for incoming files"
      description="When another device sends you files, you will be able to review the request, check available disk space, and choose a save location before accepting."
      note="Incoming transfer approval controls are currently unavailable in this preview."
      action={
        <Button variant="secondary" size="sm" disabled>
          Choose save folder
        </Button>
      }
    />
  );
}
