import { create } from "zustand";
import type { AppSettings } from "@/types/ipc";
import { nexfuseIpc } from "@/services/ipc/client";

export type ThemeMode = "light" | "dark";

interface SettingsStoreState {
  theme: ThemeMode;
  backendSettings: AppSettings | null;
  setTheme: (theme: ThemeMode) => void;
  toggleTheme: () => void;
  loadBackendSettings: () => Promise<void>;
}

const STORAGE_KEY = "nexfuse-theme";

function initialTheme(): ThemeMode {
  if (typeof window === "undefined") return "light";
  try {
    const saved = window.localStorage?.getItem(STORAGE_KEY);
    return saved === "dark" ? "dark" : "light";
  } catch {
    return "light";
  }
}

function applyTheme(theme: ThemeMode): void {
  if (typeof document !== "undefined") {
    document.documentElement.setAttribute("data-theme", theme);
  }
  if (typeof window !== "undefined") {
    try {
      window.localStorage?.setItem(STORAGE_KEY, theme);
    } catch {
      // Storage unavailable (e.g. restricted environment).
    }
  }
}

export const useSettingsStore = create<SettingsStoreState>((set) => {
  const theme = initialTheme();
  applyTheme(theme);
  return {
    theme,
    backendSettings: null,
    setTheme: (next) => {
      applyTheme(next);
      set({ theme: next });
    },
    toggleTheme: () =>
      set((s) => {
        const next: ThemeMode = s.theme === "light" ? "dark" : "light";
        applyTheme(next);
        return { theme: next };
      }),
    loadBackendSettings: async () => {
      try {
        const backendSettings = await nexfuseIpc.getAppSettings();
        set({ backendSettings });
      } catch {
        // Honest fallback: leave null when runtime is unavailable.
      }
    },
  };
});
