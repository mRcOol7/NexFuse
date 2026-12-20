import { fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { App } from "@/app/App";
import { NexFuseLogo } from "@/components/common/NexFuseLogo";
import { ConfirmDialog, ProgressBar, StorageMeter, Switch, Tabs } from "@/components/ui";
import { useAppStore } from "@/stores/appStore";
import { useSettingsStore } from "@/stores/settingsStore";
import { formatBytes, formatLinkSpeed, shortenFingerprint } from "@/utils/format";

describe("NexFuse Phase 6.2 desktop shell & design system", () => {
  beforeEach(() => {
    useAppStore.setState({ activeRoute: "overview", sidebarCollapsed: false });
    useSettingsStore.getState().setTheme("light");
  });

  it("renders grouped navigation and switches across routes with friendly copy", () => {
    render(<App />);
    expect(screen.getByRole("heading", { name: "Overview" })).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Networks" }));
    expect(screen.getByRole("heading", { name: "Networks" })).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Send" }));
    expect(screen.getByText("Ready to send files")).toBeInTheDocument();
    expect(screen.queryByText(/Phase 6\.2/i)).not.toBeInTheDocument();
  });

  it("collapses and expands the sidebar", () => {
    render(<App />);
    fireEvent.click(screen.getByRole("button", { name: "Collapse sidebar" }));
    expect(screen.getByRole("button", { name: "Expand sidebar" })).toBeInTheDocument();
  });

  it("toggles between light and dark themes", () => {
    render(<App />);
    expect(document.documentElement.getAttribute("data-theme")).toBe("light");
    fireEvent.click(screen.getByRole("button", { name: "Switch to dark theme" }));
    expect(document.documentElement.getAttribute("data-theme")).toBe("dark");
  });

  it("renders shared accessible UI components cleanly", () => {
    const onSwitch = vi.fn();
    const onTab = vi.fn();
    const onConfirm = vi.fn();

    render(
      <div>
        <NexFuseLogo variant="mono" size={24} />
        <ProgressBar value={42} max={100} label="Chunk transfer" />
        <Switch checked={false} onCheckedChange={onSwitch} label="Metered consent" />
        <Tabs
          label="Transfer modes"
          value="auto"
          onChange={onTab}
          items={[
            { id: "auto", label: "Smart Auto" },
            { id: "eco", label: "Eco" },
          ]}
        />
        <StorageMeter label="Local Disk" availableBytes={1024 * 1024 * 1024} requiredBytes={256 * 1024 * 1024} />
        <ConfirmDialog
          open
          title="Cancel transfer?"
          description="Progress will remain saved locally."
          destructive
          onConfirm={onConfirm}
          onCancel={() => {}}
        />
      </div>,
    );

    expect(screen.getByRole("progressbar", { name: "Chunk transfer" })).toHaveAttribute("aria-valuenow", "42");
    fireEvent.click(screen.getByRole("switch", { name: "Metered consent" }));
    expect(onSwitch).toHaveBeenCalledWith(true);
    fireEvent.click(screen.getByRole("tab", { name: "Eco" }));
    expect(onTab).toHaveBeenCalledWith("eco");
    fireEvent.click(screen.getByRole("button", { name: "Confirm" }));
    expect(onConfirm).toHaveBeenCalledTimes(1);
  });

  it("formats bytes, link speeds, and fingerprints accurately", () => {
    expect(formatBytes(0)).toBe("0 B");
    expect(formatBytes(4 * 1024 * 1024)).toBe("4.0 MiB");
    expect(formatLinkSpeed(0)).toBe("No link");
    expect(formatLinkSpeed(72_200_000)).toBe("72.2 Mbps");
    expect(shortenFingerprint(null)).toBe("Not initialized");
    expect(shortenFingerprint("0123456789abcdef0123456789abcdef")).toBe(
      "01234567…89abcdef",
    );
  });
});
