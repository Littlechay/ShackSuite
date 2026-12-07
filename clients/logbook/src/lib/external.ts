// Opening web pages outside the program, in the user's browser. In the Logbook window this
// goes through Tauri's opener plugin (see src-tauri); in a plain browser (`npm run dev`), a
// new tab.

/** VOACAP Online, for predictions in more detail than the built-in model gives. */
export const VOACAP_URL = "https://www.voacap.com/prediction.html";

type TauriInternals = { invoke: (cmd: string, args: Record<string, unknown>) => Promise<unknown> };

export function openExternal(url: string): void {
  const tauri = (globalThis as { __TAURI_INTERNALS__?: TauriInternals }).__TAURI_INTERNALS__;
  const inTab = () => void window.open(url, "_blank", "noopener,noreferrer");
  if (tauri?.invoke) {
    tauri.invoke("plugin:opener|open_url", { url }).catch(inTab);
  } else {
    inTab();
  }
}
