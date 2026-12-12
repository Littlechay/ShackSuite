// Full screen (F11). In the Logbook window this asks Tauri to make the window full screen,
// hiding the title bar and the taskbar; in a plain browser (`npm run dev`), the browser's own
// full screen.

type TauriInternals = {
  invoke: (cmd: string, args: Record<string, unknown>) => Promise<unknown>;
  metadata?: { currentWindow?: { label?: string } };
};

/** This window: the main one, or a screen opened in its own (popout.ts). */
const WINDOW =
  (globalThis as { __TAURI_INTERNALS__?: TauriInternals }).__TAURI_INTERNALS__?.metadata?.currentWindow?.label ?? "main";

/** Switches full screen on or off. */
export async function toggleFullscreen(): Promise<void> {
  const tauri = (globalThis as { __TAURI_INTERNALS__?: TauriInternals }).__TAURI_INTERNALS__;
  if (tauri?.invoke) {
    const on = (await tauri.invoke("plugin:window|is_fullscreen", { label: WINDOW })) === true;
    await tauri.invoke("plugin:window|set_fullscreen", { label: WINDOW, value: !on });
    return;
  }
  if (document.fullscreenElement) await document.exitFullscreen();
  else await document.documentElement.requestFullscreen();
}
