import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { DesktopEventPayload } from "@/types/ipc";

export const BACKEND_EVENT_CHANNEL = "nexfuse://backend-event";

export type BackendEventHandler = (event: DesktopEventPayload) => void;

/**
 * Subscribes to bounded backend-to-frontend IPC events with automatic fallback
 * when running outside the Tauri shell (e.g. unit tests / browser preview).
 */
export async function subscribeBackendEvents(
  handler: BackendEventHandler,
  throttleProgressMs = 150,
): Promise<UnlistenFn> {
  if (typeof window === "undefined" || !("__TAURI_INTERNALS__" in window)) {
    return () => {};
  }

  let lastProgressAt = 0;
  return listen<DesktopEventPayload>(BACKEND_EVENT_CHANNEL, (msg) => {
    const payload = msg.payload;
    if (
      payload.type === "transfer_progress" ||
      payload.type === "path_throughput_updated" ||
      payload.type === "chunk_progress_updated"
    ) {
      const now = performance.now();
      if (now - lastProgressAt < throttleProgressMs) {
        return;
      }
      lastProgressAt = now;
    }
    handler(payload);
  });
}
