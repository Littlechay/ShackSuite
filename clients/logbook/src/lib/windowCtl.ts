// The Logbook's own window: its zoom, keeping it on top, and docking it as a side strip or a
// log bar. In the Logbook these ask Tauri; in a plain browser (`npm run dev`) zoom falls back
// to CSS and the rest do nothing.

type TauriInternals = {
  invoke: (cmd: string, args?: Record<string, unknown>) => Promise<unknown>;
  metadata?: { currentWindow?: { label?: string } };
};

/** This window's label: "main", or a pop-out's (see popout.ts). */
const WINDOW =
  (globalThis as { __TAURI_INTERNALS__?: TauriInternals }).__TAURI_INTERNALS__?.metadata?.currentWindow?.label ?? "main";

function tauri(): TauriInternals | null {
  const t = (globalThis as { __TAURI_INTERNALS__?: TauriInternals }).__TAURI_INTERNALS__;
  return t?.invoke ? t : null;
}

/** Whether the Logbook is running in its own window (not a browser tab). */
export function inTauri(): boolean {
  return tauri() !== null;
}

/** Text and controls larger or smaller, as Ctrl + and Ctrl − do in a browser. The window's
 *  layout follows, since the page then has fewer or more pixels to lay out in. */
export async function setZoom(factor: number): Promise<void> {
  const t = tauri();
  if (t) {
    await t.invoke("plugin:webview|set_webview_zoom", { label: WINDOW, value: factor });
    return;
  }
  // A browser: the CSS zoom property does much the same for the page.
  (document.documentElement.style as CSSStyleDeclaration & { zoom: string }).zoom = factor === 1 ? "" : String(factor);
}

export async function setAlwaysOnTop(on: boolean): Promise<void> {
  await tauri()?.invoke("plugin:window|set_always_on_top", { label: WINDOW, value: on });
}

interface Physical {
  x: number;
  y: number;
  width: number;
  height: number;
}

interface Monitor {
  scaleFactor: number;
  workArea: { position: { x: number; y: number }; size: { width: number; height: number } };
}

/** Where the window was before it was docked, so it can go back. */
export interface WindowPlace {
  x: number;
  y: number;
  width: number;
  height: number;
}

async function place(t: TauriInternals): Promise<WindowPlace> {
  const pos = (await t.invoke("plugin:window|outer_position", { label: WINDOW })) as { x: number; y: number };
  const size = (await t.invoke("plugin:window|inner_size", { label: WINDOW })) as { width: number; height: number };
  return { x: pos.x, y: pos.y, width: size.width, height: size.height };
}

async function moveTo(t: TauriInternals, to: Physical): Promise<void> {
  await t.invoke("plugin:window|set_size", { label: WINDOW, value: { Physical: { width: Math.round(to.width), height: Math.round(to.height) } } });
  await t.invoke("plugin:window|set_position", { label: WINDOW, value: { Physical: { x: Math.round(to.x), y: Math.round(to.y) } } });
}

/** Where the window is now and its size, or null where there is no window to ask (a browser). */
export async function currentPlace(): Promise<WindowPlace | null> {
  const t = tauri();
  return t ? place(t) : null;
}

/** Moves the window to a place it had before, if it is on a screen now; returns whether it
 *  was moved. A place on a screen that isn't plugged in now is left alone. */
export async function moveWindow(to: WindowPlace): Promise<boolean> {
  const t = tauri();
  if (!t) return false;
  const screens = (await t.invoke("plugin:window|available_monitors", { label: WINDOW })) as Monitor[] | null;
  const on = (screens ?? []).some((m) => {
    const { position: p, size: z } = m.workArea;
    return to.x + 40 >= p.x && to.x + 40 < p.x + z.width && to.y + 20 >= p.y && to.y + 20 < p.y + z.height;
  });
  if (!on) return false;
  await moveTo(t, to);
  return true;
}

/**
 * Opens a screen in a window of its own (see popout.ts), or brings it to the front if it is
 * open already. In a browser, a new browser window.
 */
export async function openPopout(view: string, title: string): Promise<void> {
  const url = `index.html#view=${encodeURIComponent(view)}`;
  const label = `popout-${view}`;
  const t = tauri();
  if (!t) {
    window.open(`/${url}`, label, "width=1000,height=760");
    return;
  }
  try {
    await t.invoke("plugin:webview|create_webview_window", {
      options: { label, url, title: `Shack Suite: ${title}`, width: 1000, height: 760, minWidth: 340, minHeight: 240, dragDropEnabled: false },
    });
  } catch (e) {
    // Open already: bring it forward instead.
    if (String(e).includes("already exists")) await t.invoke("plugin:window|set_focus", { label });
    else throw e;
  }
}

/** The strip's width and the bar's height, in the screen's logical pixels (as at 100%). */
export const STRIP_WIDTH = 360;
export const BAR_HEIGHT = 190;

/**
 * Docks the window: a narrow strip down the right edge of the screen, or a bar along its
 * bottom, kept on top of other windows. Returns where the window was, to go back to, or null
 * where there is no window to move (a browser).
 */
export async function dock(shape: "strip" | "bar"): Promise<WindowPlace | null> {
  const t = tauri();
  if (!t) return null;
  const before = await place(t);
  const monitor = (await t.invoke("plugin:window|current_monitor", { label: WINDOW })) as Monitor | null;
  if (!monitor) return before;
  const { position: at, size } = monitor.workArea;
  const scale = monitor.scaleFactor || 1;
  // The window's frame (title bar, borders) around the page, so the outside fits the screen.
  const outer = (await t.invoke("plugin:window|outer_size", { label: WINDOW })) as { width: number; height: number };
  const frameW = Math.max(0, outer.width - before.width);
  const frameH = Math.max(0, outer.height - before.height);
  if (shape === "strip") {
    const width = STRIP_WIDTH * scale;
    await moveTo(t, { x: at.x + size.width - width - frameW, y: at.y, width, height: size.height - frameH });
  } else {
    const height = BAR_HEIGHT * scale;
    await moveTo(t, { x: at.x, y: at.y + size.height - height - frameH, width: size.width - frameW, height });
  }
  await setAlwaysOnTop(true);
  return before;
}

/** Puts the window back where it was before docking. */
export async function undock(back: WindowPlace | null, onTop: boolean): Promise<void> {
  const t = tauri();
  if (!t) return;
  if (back) await moveTo(t, back);
  await setAlwaysOnTop(onTop);
}
