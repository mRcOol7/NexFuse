import { create } from "zustand";
import type { ApiError, TransferSummaryItem } from "@/types/ipc";
import { nexfuseIpc } from "@/services/ipc/client";

interface TransferStoreState {
  active: TransferSummaryItem[];
  history: TransferSummaryItem[];
  loading: boolean;
  error: ApiError | null;
  refresh: () => Promise<void>;
}

export const useTransferStore = create<TransferStoreState>((set) => ({
  active: [],
  history: [],
  loading: false,
  error: null,
  refresh: async () => {
    set({ loading: true, error: null });
    try {
      const [active, history] = await Promise.all([
        nexfuseIpc.getActiveTransferStatus(),
        nexfuseIpc.listTransferHistory(),
      ]);
      set({ active, history, loading: false });
    } catch (err) {
      set({ loading: false, error: err as ApiError });
    }
  },
}));
