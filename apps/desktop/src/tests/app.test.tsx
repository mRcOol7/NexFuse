import { fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it } from "vitest";
import { App } from "@/app/App";
import { useAppStore } from "@/stores/appStore";
import { useSettingsStore } from "@/stores/settingsStore";
import { formatBytes, formatLinkSpeed, shortenFingerprint } from "@/utils/format";

describe("NexFuse desktop shell", () => {
  beforeEach(() => {
    useAppStore.setState({ activeRoute: "overview", sidebarCollapsed: false });
    useSettingsStore.getState().setTheme("light");
  });

  it("renders navigation items and switches screens", () => {
    render(<App />);
    expect(screen.getByRole("heading", { name: "Overview" })).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Networks" }));
    expect(screen.getByRole("heading", { name: "Networks" })).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Send" }));
    expect(
      screen.getByText("Send workflow coming in Phase 6.2"),
    ).toBeInTheDocument();
  });

  it("collapses and expands the sidebar", () => {
    render(<App />);
    const collapseBtn = screen.getByRole("button", { name: "Collapse sidebar" });
    fireEvent.click(collapseBtn);
    expect(
      screen.getByRole("button", { name: "Expand sidebar" }),
    ).toBeInTheDocument();
  });

  it("toggles between light and dark themes", () => {
    render(<App />);
    expect(document.documentElement.getAttribute("data-theme")).toBe("light");
    fireEvent.click(screen.getByRole("button", { name: "Switch to dark theme" }));
    expect(document.documentElement.getAttribute("data-theme")).toBe("dark");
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
