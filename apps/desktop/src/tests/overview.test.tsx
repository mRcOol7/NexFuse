import { fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { MultipathVisualizer } from "@/components/charts";
import { ActiveTransfersSection } from "@/features/overview/components/ActiveTransfersSection";
import { DestinationStorageCard } from "@/features/overview/components/DestinationStorageCard";
import { NearbyDevicesSection } from "@/features/overview/components/NearbyDevicesSection";
import { NetworkConnectionsSection } from "@/features/overview/components/NetworkConnectionsSection";
import { QuickActions } from "@/features/overview/components/QuickActions";
import { RecentTransfersSection } from "@/features/overview/components/RecentTransfersSection";
import type { NetworkAdapterInfo, TransferSummaryItem } from "@/types/ipc";

// Strictly test-only fixtures (never imported by production bundles).
const FIXTURE_ADAPTERS: NetworkAdapterInfo[] = [
  {
    stable_id: "eth-1",
    friendly_name: "Ethernet",
    description: "Realtek PCIe GbE Family Controller",
    interface_index: 5,
    kind: "Ethernet",
    is_up: true,
    link_speed_bps: 1_000_000_000,
    ipv4_addresses: ["192.168.10.1"],
    ipv6_addresses: [],
    metered: "Unmetered",
  },
  {
    stable_id: "wifi-1",
    friendly_name: "Wi-Fi",
    description: "Killer Wi-Fi 6 AX1650i",
    interface_index: 12,
    kind: "WiFi",
    is_up: true,
    link_speed_bps: 866_700_000,
    ipv4_addresses: ["192.168.1.20"],
    ipv6_addresses: [],
    metered: "Unknown",
  },
  {
    stable_id: "loop-1",
    friendly_name: "Loopback Pseudo-Interface 1",
    description: "Software Loopback Interface 1",
    interface_index: 1,
    kind: "Loopback",
    is_up: true,
    link_speed_bps: 1_073_741_824,
    ipv4_addresses: ["127.0.0.1"],
    ipv6_addresses: [],
    metered: "Unmetered",
  },
  {
    stable_id: "vm-1",
    friendly_name: "VMware Virtual Ethernet Adapter",
    description: "VMware Virtual Adapter",
    interface_index: 19,
    kind: "Ethernet",
    is_up: true,
    link_speed_bps: 100_000_000,
    ipv4_addresses: ["192.168.56.1"],
    ipv6_addresses: [],
    metered: "Unknown",
  },
];

describe("Phase 6.3 Overview dashboard components", () => {
  beforeEach(() => {
    vi.clearAllMocks();
  });

  it("navigates via Send and Receive quick actions", () => {
    const onNavigate = vi.fn();
    render(<QuickActions onNavigate={onNavigate} />);
    fireEvent.click(screen.getByRole("button", { name: "Open Send" }));
    fireEvent.click(screen.getByRole("button", { name: "Open Receive" }));
    expect(onNavigate).toHaveBeenNthCalledWith(1, "send");
    expect(onNavigate).toHaveBeenNthCalledWith(2, "receive");
  });

  it("filters out loopback and virtual adapters and disclaims link speed", () => {
    render(
      <NetworkConnectionsSection
        adapters={FIXTURE_ADAPTERS}
        loading={false}
        unavailable={false}
        onNavigate={() => {}}
      />,
    );
    expect(screen.getByText("Ethernet")).toBeInTheDocument();
    expect(screen.getByText("Wi-Fi")).toBeInTheDocument();
    expect(screen.queryByText(/Loopback/i)).not.toBeInTheDocument();
    expect(screen.queryByText(/VMware/i)).not.toBeInTheDocument();
    expect(screen.getAllByText(/not transfer speed/i)).toHaveLength(2);
  });

  it("renders all nearby device states honestly", () => {
    const { rerender } = render(
      <NearbyDevicesSection state="unavailable" devices={[]} onNavigate={() => {}} />,
    );
    expect(screen.getByText(/discovery is currently unavailable/i)).toBeInTheDocument();

    rerender(<NearbyDevicesSection state="searching" devices={[]} onNavigate={() => {}} />);
    expect(screen.getByText(/Searching your local network/i)).toBeInTheDocument();

    rerender(<NearbyDevicesSection state="failed" devices={[]} onNavigate={() => {}} />);
    expect(screen.getByText(/Unable to scan/i)).toBeInTheDocument();

    rerender(
      <NearbyDevicesSection
        state="discovered"
        devices={[
          {
            id: "dev-1",
            name: "Studio Laptop — ગુજરાતી",
            os: "Windows 11",
            trusted: true,
            reachable: true,
            pathsLabel: "Ethernet + Wi-Fi",
          },
        ]}
        onNavigate={() => {}}
      />,
    );
    expect(screen.getByText("Studio Laptop — ગુજરાતી")).toBeInTheDocument();
    expect(screen.getByText("Trusted")).toBeInTheDocument();
    expect(screen.getByText("Reachable")).toBeInTheDocument();
  });

  it("renders active multipath transfer and dashed inactive visualizer without peer", () => {
    const { rerender } = render(
      <MultipathVisualizer
        peerConnected={false}
        paths={[{ id: "w1", label: "Wi-Fi", kind: "WiFi", state: "connected" }]}
      />,
    );
    expect(screen.getByText("No peer")).toBeInTheDocument();
    expect(screen.getByTestId("dashed-inactive-path")).toBeInTheDocument();
    expect(screen.getByText("Local only")).toBeInTheDocument();

    rerender(<MultipathVisualizer paths={[]} />);
    expect(screen.getByText("No peer")).toBeInTheDocument();
    expect(screen.getByText("Waiting for connection")).toBeInTheDocument();

    rerender(
      <ActiveTransfersSection
        transfers={[
          {
            id: "tx-1",
            name: "project-backup-हिंदी.tar",
            direction: "Send",
            peerLabel: "Workstation B",
            state: "Transferring",
            transferredBytes: 512 * 1024 * 1024,
            totalBytes: 1024 * 1024 * 1024,
            speedMibPerSec: 112.4,
            etaSeconds: 5,
            paths: [
              { id: "p1", label: "Ethernet", kind: "Ethernet", state: "transferring", measuredMibPerSec: 84.2, sharePct: 75 },
              { id: "p2", label: "Wi-Fi", kind: "WiFi", state: "transferring", measuredMibPerSec: 28.2, sharePct: 25 },
            ],
          },
        ]}
        onNavigate={() => {}}
      />,
    );
    expect(screen.getByText("project-backup-हिंदी.tar")).toBeInTheDocument();
    expect(screen.getByText("84.2 MiB/s")).toBeInTheDocument();
    expect(screen.getByText("28.2 MiB/s")).toBeInTheDocument();
    expect(screen.getByText(/112\.4 MiB\/s/)).toBeInTheDocument();
  });

  it("caps recent transfers at 5 and shows low-storage warning", () => {
    const items: TransferSummaryItem[] = Array.from({ length: 7 }, (_, i) => ({
      transfer_id: `tx-${i + 1}`,
      peer_id: "peer-1",
      direction: i % 2 === 0 ? "Send" : "Receive",
      state: "Completed",
      updated_at_ms: 1700000000000 + i * 1000,
    }));

    render(
      <>
        <RecentTransfersSection items={items} unavailable={false} onNavigate={() => {}} />
        <DestinationStorageCard
          configuredDestination={null}
          availableBytes={4 * 1024 * 1024 * 1024}
          unavailable={false}
          onNavigate={() => {}}
        />
      </>,
    );
    expect(screen.getByText("tx-5")).toBeInTheDocument();
    expect(screen.queryByText("tx-6")).not.toBeInTheDocument();
    expect(screen.getByText(/No receiving folder configured/i)).toBeInTheDocument();
    expect(screen.getByText(/destination not set/i)).toBeInTheDocument();
    expect(screen.getByText(/Low available storage detected/i)).toBeInTheDocument();
  });
});
