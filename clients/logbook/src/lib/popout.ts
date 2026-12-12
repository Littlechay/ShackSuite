// Screens in windows of their own: the map, the DX cluster or WSJT-X opened beside the
// Logbook, on a second screen say. A pop-out is the same app opened with `#view=map` (and so
// on), showing just that screen. It talks to the same server as the main window, so its lists
// stay current by themselves; a QSO started in it (a double-clicked spot, say) is passed to the
// main window's log form over a BroadcastChannel.

import type { EntryPrefill } from "@shacksuite/ui";

export type PopoutView = "map" | "cluster" | "wsjtx";
export const POPOUT_VIEWS: PopoutView[] = ["map", "cluster", "wsjtx"];
export const POPOUT_TITLES: Record<PopoutView, string> = { map: "Map", cluster: "DX Cluster", wsjtx: "WSJT-X" };

// Opened as index.html#view=map (the address a Tauri window is given); ?view=map works too.
const asked =
  new URLSearchParams(window.location.hash.replace(/^#/, "")).get("view") ?? new URLSearchParams(window.location.search).get("view");
/** The screen this window shows on its own, or null for the main window. */
export const popoutView: PopoutView | null = POPOUT_VIEWS.includes(asked as PopoutView) ? (asked as PopoutView) : null;

type Message = { type: "prefill"; prefill: EntryPrefill };
const channel: BroadcastChannel | null = typeof BroadcastChannel === "function" ? new BroadcastChannel("shacksuite") : null;

/** From a pop-out: start a QSO in the main window. */
export function sendPrefill(prefill: EntryPrefill): void {
  channel?.postMessage({ type: "prefill", prefill } satisfies Message);
}

/** In the main window: QSOs started in pop-outs. Returns a function that stops listening. */
export function onPrefill(handle: (prefill: EntryPrefill) => void): () => void {
  if (!channel) return () => {};
  const listen = (e: MessageEvent<Message>) => {
    if (e.data?.type === "prefill") handle(e.data.prefill);
  };
  channel.addEventListener("message", listen);
  return () => channel.removeEventListener("message", listen);
}
