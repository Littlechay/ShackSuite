// Layout profiles: named setups for this computer, such as "Home shack" and "Portable", each
// remembering the window's place and size, whether it is docked, the size of controls and
// text, the colour theme, and the operating panel. Choosing one puts them all back at once.
// Kept in local storage, like the choices they hold.

import { display, type DensityChoice, type Dock } from "./display.svelte";
import { layout, PANEL_PLACES, type PanelPlace } from "./layoutPrefs.svelte";
import { theme, type ThemeChoice } from "./theme.svelte";
import { currentPlace, moveWindow, type WindowPlace } from "./windowCtl";

const KEY = "shacksuite.profiles";

export interface LayoutProfile {
  name: string;
  /** Where the window was, or null when saved in a browser. */
  window: WindowPlace | null;
  dock: Dock;
  density: DensityChoice;
  zoom: number;
  onTop: boolean;
  theme: ThemeChoice;
  panel: boolean;
  place: PanelPlace;
}

function valid(p: Partial<LayoutProfile>): LayoutProfile | null {
  if (typeof p.name !== "string" || !p.name.trim()) return null;
  const w = p.window;
  return {
    name: p.name.trim(),
    window: w && [w.x, w.y, w.width, w.height].every(Number.isFinite) ? { x: w.x, y: w.y, width: w.width, height: w.height } : null,
    dock: p.dock === "strip" || p.dock === "bar" ? p.dock : "none",
    density: p.density === "compact" || p.density === "comfy" ? p.density : "auto",
    zoom: typeof p.zoom === "number" && p.zoom >= 0.5 && p.zoom <= 2 ? p.zoom : 1,
    onTop: p.onTop === true,
    theme: p.theme === "light" || p.theme === "dark" || p.theme === "contrast" ? p.theme : "system",
    panel: p.panel !== false,
    place: p.place && PANEL_PLACES.includes(p.place) ? p.place : "auto",
  };
}

function load(): LayoutProfile[] {
  try {
    const list = JSON.parse(localStorage.getItem(KEY) ?? "[]") as Partial<LayoutProfile>[];
    return Array.isArray(list) ? list.map(valid).filter((p): p is LayoutProfile => p !== null) : [];
  } catch {
    return [];
  }
}

class Profiles {
  list = $state<LayoutProfile[]>(load());
  /** The profile last chosen or saved, while nothing has been changed by hand since. */
  current = $state<string | null>(null);

  #save(): void {
    try {
      localStorage.setItem(KEY, JSON.stringify(this.list));
    } catch {
      // Not saved; the profiles last until the app is closed.
    }
  }

  /** Saves the layout as it is now under a name, replacing a profile of the same name. */
  async saveAs(name: string): Promise<void> {
    const clean = name.trim();
    if (!clean) return;
    const profile: LayoutProfile = {
      name: clean,
      window: await currentPlace().catch(() => null),
      dock: display.dock,
      density: display.densityChoice,
      zoom: display.zoom,
      onTop: display.onTop,
      theme: theme.choice,
      panel: layout.panel,
      place: layout.place,
    };
    const at = this.list.findIndex((p) => p.name.toLowerCase() === clean.toLowerCase());
    this.list = at >= 0 ? this.list.map((p, i) => (i === at ? profile : p)) : [...this.list, profile];
    this.current = clean;
    this.#save();
  }

  /** Puts a profile's layout back. Returns a note when its window place is on a screen that
   *  isn't connected now (the rest is still applied). */
  async apply(name: string): Promise<string | null> {
    const p = this.list.find((x) => x.name === name);
    if (!p) return null;
    theme.set(p.theme);
    display.densityChoice = p.density;
    layout.panel = p.panel;
    layout.place = p.place;
    await display.setZoomTo(p.zoom);
    await display.setOnTop(p.onTop);
    let note: string | null = null;
    if (p.dock !== "none") {
      // Docking finds the screen's edge itself, so a docked profile works on any screen.
      await display.setDock("none");
      await display.setDock(p.dock);
    } else {
      await display.setDock("none");
      if (p.window && !(await moveWindow(p.window))) {
        note = `${p.name}'s window was on a screen that isn't connected now, so the window stays where it is.`;
      }
    }
    this.current = p.name;
    return note;
  }

  remove(name: string): void {
    this.list = this.list.filter((p) => p.name !== name);
    if (this.current === name) this.current = null;
    this.#save();
  }

  rename(from: string, to: string): void {
    const clean = to.trim();
    if (!clean || this.list.some((p) => p.name !== from && p.name.toLowerCase() === clean.toLowerCase())) return;
    this.list = this.list.map((p) => (p.name === from ? { ...p, name: clean } : p));
    if (this.current === from) this.current = clean;
    this.#save();
  }
}

export const profiles = new Profiles();
