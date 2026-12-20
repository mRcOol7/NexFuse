import { ArrowUpFromLine } from "lucide-react";
import { EmptyState } from "@/components/common/EmptyState";
import { Button } from "@/components/ui";

export function SendScreen() {
  return (
    <EmptyState
      icon={ArrowUpFromLine}
      title="Ready to send files"
      description="File and folder selection, nearby device picking, and transfer mode options will be enabled here so you can share files directly over your local networks."
      note="Interactive sending is currently unavailable in this preview."
      action={
        <Button variant="primary" size="sm" disabled>
          Select files or folders
        </Button>
      }
    />
  );
}
