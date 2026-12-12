// How the Logbook is drawn on this computer: control density, text zoom, keeping the window
// on top, and whether it is docked as a side strip or a log bar. Like the theme, these are
// choices for this computer, kept in local storage.
//
// Density is applied as `data-density="compact"` or `"comfy"` on the <html> element, and
// app.css sizes controls and spacing from it. Automatic picks Comfy on a touch screen
// (a coarse pointer) and Compact with a mouse, and follows a 2-in-1 as it changes between the
// two. public/theme-init.js applies it before the first paint; the two must agree on the key.

import { dock, setAlwaysOnTop, setZoom, undock, type WindowPlace } from "./windowCtl";
import { popoutView } from "./popout";

export type DensityChoice = "auto" | "compact" | "comfy";
export type Dock = "none" | "strip" | "bar";

/** The zoom steps Ctrl + and Ctrl − move through. */
export const ZOOMS = [0.8, 0.9, 1, 1.1, 1.25, 1.4, 1.5] as const;

const KEY = "shacksuite.display";

interface Stored {
  density: DensityChoice;
  zoom: number;
  onTop: boolean;
  dock: Dock;
  /** Where the window was before docking. */
  undocked: WindowPlace | null;
}

const DEFAULTS: Stored = { density: "auto", zoom: 1, onTop: false, dock: "none", undocked: null };

function load(): Stored {
  try {
    const s = JSON.parse(localStorage.getItem(KEY) ?? "null") as Partial<Stored> | null;
    if (!s) return { ...DEFAULTS };
    const u = s.undocked;
    return {
      density: s.density === "compact" || s.density === "comfy" ? s.density : "auto",
      zoom: typeof s.zoom === "number" && s.zoom >= 0.5 && s.zoom <= 2 ? s.zoom : 1,
      onTop: s.onTop === true,
      dock: s.dock === "strip" || s.dock === "bar" ? s.dock : "none",
      undocked:
        u && [u.x, u.y, u.width, u.height].every(Number.isFinite) ? { x: u.x, y: u.y, width: u.width, height: u.height } : null,
    };
  } catch {
    return { ...DEFAULTS };
  }
}

class Display {
  #s = $state<Stored>(load());
  #coarse = window.matchMedia("(pointer: coarse)");
  /** Whether the main pointer is a finger, kept as state so the density follows it. */
  #touch = $state(this.#coarse.matches);

  constructor() {
    this.#coarse.addEventListener("change", (e) => (this.#touch = e.matches));
    $effect.root(() => {
      $effect(() => {
        const json = JSON.stringify(this.#s);
        try {
          localStorage.setItem(KEY, json);
        } catch {
          // Not saved; it still applies until the app is closed.
        }
      });
      $effect(() => {
        document.documentElement.dataset.density = this.density;
      });
    });
    // The window as it was left: zoom and on top. Docking is remembered by the window's own
    // size, which Tauri keeps, so it isn't redone here.
    if (this.#s.zoom !== 1) void setZoom(this.#s.zoom).catch(() => {});
    // A screen in its own window (popout.ts) leaves docking and on-top to the main window.
    if (!popoutView && (this.#s.onTop || this.#s.dock !== "none")) void setAlwaysOnTop(true).catch(() => {});
  }

  get densityChoice(): DensityChoice {
    return this.#s.density;
  }
  set densityChoice(c: DensityChoice) {
    this.#s.density = c;
  }
  /** The density in use. */
  get density(): "compact" | "comfy" {
    if (this.#s.density !== "auto") return this.#s.density;
    return this.#touch ? "comfy" : "compact";
  }
  get touch(): boolean {
    return this.#touch;
  }

  get zoom(): number {
    return this.#s.zoom;
  }
  async setZoomTo(factor: number): Promise<void> {
    const z = Math.round(Math.min(1.5, Math.max(0.8, factor)) * 100) / 100;
    this.#s.zoom = z;
    await setZoom(z);
  }
  /** One step larger (+1) or smaller (−1). */
  async stepZoom(dir: 1 | -1): Promise<void> {
    const z = this.#s.zoom;
    // The next step past the current zoom, whether or not it is on a step now.
    const next = dir > 0 ? ZOOMS.find((s) => s > z + 0.001) : [...ZOOMS].reverse().find((s) => s < z - 0.001);
    if (next !== undefined) await this.setZoomTo(next);
  }

  get onTop(): boolean {
    return this.#s.onTop;
  }
  async setOnTop(on: boolean): Promise<void> {
    this.#s.onTop = on;
    // Docked, the window stays on top anyway.
    if (this.#s.dock === "none") await setAlwaysOnTop(on);
  }

  get dock(): Dock {
    return this.#s.dock;
  }
  /** Docks the window as a strip or a bar, or ("none") puts it back as it was. */
  async setDock(to: Dock): Promise<void> {
    if (to === this.#s.dock) return;
    if (to === "none") {
      const back = this.#s.undocked;
      this.#s.dock = "none";
      this.#s.undocked = null;
      await undock(back, this.#s.onTop);
      return;
    }
    // From one dock to the other, go back to the first undocked place afterwards.
    const keep = this.#s.dock === "none" ? null : this.#s.undocked;
    const before = await dock(to);
    this.#s.undocked = keep ?? before;
    this.#s.dock = to;
  }
}

export const display = new Display();
