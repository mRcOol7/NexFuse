import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { AdapterManagerCard } from "@/features/networks/components/AdapterManagerCard";
import { WifiSection } from "@/features/networks/components/WifiSection";
import type { NetworkAdapterInfo, WifiSnapshotResponse } from "@/types/ipc";

const METERED_USB: NetworkAdapterInfo = {
  stable_id: "usb-1",
  friendly_name: "USB Tethering",
  description: "Remote NDIS Compatible Device",
  interface_index: 22,
  kind: "UsbTetherOrMobile",
  is_up: true,
  link_speed_bps: 425_000_000,
  ipv4_addresses: ["192.168.42.10"],
  ipv6_addresses: [],
  metered: "Metered",
};

const WIFI_SINGLE_RADIO: WifiSnapshotResponse = {
  interface_count: 1,
  interfaces: [{ description: "Wi-Fi 6 Adapter", state_code: 1 }],
  networks: [
    {
      interface_description: "Wi-Fi 6 Adapter",
      ssid: "Office-5GHz-ગુજરાતી",
      signal_quality_pct: 84,
      security_enabled: true,
      is_connected: true,
    },
    {
      interface_description: "Wi-Fi 6 Adapter",
      ssid: "Very-Long-Workshop-Network-Name-Testing-Overflow",
      signal_quality_pct: 61,
      security_enabled: false,
      is_connected: false,
    },
  ],
  scan_note: null,
};

describe("Phase 6.4 Network Connection Manager", () => {
  it("expands technical details and gates metered adapter enable behind consent callback", () => {
    const onAllow = vi.fn();
    const onConsent = vi.fn();
    render(
      <AdapterManagerCard
        adapter={METERED_USB}
        allowedForTransfers={false}
        manualMode
        manualSelected={false}
        onToggleAllowed={onAllow}
        onToggleManual={() => {}}
        onRequestMeteredConsent={onConsent}
      />,
    );

    fireEvent.click(screen.getByRole("switch", { name: /Allow USB Tethering/i }));
    expect(onConsent).toHaveBeenCalledTimes(1);
    expect(onAllow).not.toHaveBeenCalled();

    fireEvent.click(screen.getByRole("button", { name: "Details" }));
    expect(screen.getByText("192.168.42.10")).toBeInTheDocument();
    expect(screen.getByText("22")).toBeInTheDocument();
    expect(screen.getByText(/Not yet measured/i)).toBeInTheDocument();
  });

  it("shows single-radio Wi-Fi limitation warning, Unicode/long SSIDs, and triggers switch callback", () => {
    const onSwitch = vi.fn();
    const onScan = vi.fn();
    render(
      <WifiSection
        wifi={WIFI_SINGLE_RADIO}
        scanning={false}
        onScan={onScan}
        onRequestSwitch={onSwitch}
      />,
    );

    expect(screen.getByText("Single Wi-Fi adapter detected")).toBeInTheDocument();
    expect(screen.getByText("Office-5GHz-ગુજરાતી")).toBeInTheDocument();
    expect(screen.getByText("Very-Long-Workshop-Network-Name-Testing-Overflow")).toBeInTheDocument();
    expect(screen.getByText("Open")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Scan Wi-Fi" }));
    expect(onScan).toHaveBeenCalledTimes(1);

    fireEvent.click(screen.getByRole("button", { name: "Switch" }));
    expect(onSwitch).toHaveBeenCalledWith(WIFI_SINGLE_RADIO.networks[1]);
  });
});
