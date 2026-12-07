// Layout choices for this computer: which notes are open below each list, the operating
// panel, and where the map's key sits. Like the other display choices they are kept in the
// webview's local storage, not on the server.

const KEY = "shacksuite.layout";

/** Where the operating panel goes. `auto` puts it beside the views on a wide window and
 *  below them on a narrower one (4:3 and the like). */
export type PanelPlace = "auto" | "right" | "left" | "top" | "bottom";
export const PANEL_PLACES: PanelPlace[] = ["auto", "right", "left", "top", "bottom"];

/** The map key's corner offset, in pixels from the map's top left, or null for its
 *  default place (bottom left). */
export interface KeySpot {
  x: number;
  y: number;
}

interface Stored {
  footers: Record<string, boolean>;
  panel: boolean;
  /** The operating panel on the Log too. Off: the Log gets the whole window. */
  panelOnLog: boolean;
  place: PanelPlace;
  keyOpen: boolean;
  keySpot: KeySpot | null;
}

const DEFAULTS: Stored = {
  footers: {},
  panel: true,
  panelOnLog: false,
  place: "auto",
  keyOpen: true,
  keySpot: null,
};

export { wideEnough } from "@shacksuite/ui";

function load(): Stored {
  try {
    const saved = JSON.parse(localStorage.getItem(KEY) ?? "null") as Partial<Stored> | null;
    if (!saved) return structuredClone(DEFAULTS);
    const spot = saved.keySpot;
    return {
      footers: typeof saved.footers === "object" && saved.footers ? { ...saved.footers } : {},
      panel: typeof saved.panel === "boolean" ? saved.panel : DEFAULTS.panel,
      panelOnLog: typeof saved.panelOnLog === "boolean" ? saved.panelOnLog : DEFAULTS.panelOnLog,
      place: saved.place && PANEL_PLACES.includes(saved.place) ? saved.place : DEFAULTS.place,
      keyOpen: typeof saved.keyOpen === "boolean" ? saved.keyOpen : DEFAULTS.keyOpen,
      keySpot:
        spot && Number.isFinite(spot.x) && Number.isFinite(spot.y) ? { x: spot.x, y: spot.y } : null,
    };
  } catch {
    return structuredClone(DEFAULTS);
  }
}

class LayoutPrefs {
  #s = $state<Stored>(load());

  constructor() {
    $effect.root(() => {
      $effect(() => {
        const json = JSON.stringify(this.#s);
        try {
          localStorage.setItem(KEY, json);
        } catch {
          // Not saved; it still applies until the app is closed.
        }
      });
    });
  }

  /** Whether the key and notes below a list are open. Closed until opened. */
  footerOpen(id: string): boolean {
    return this.#s.footers[id] ?? false;
  }
  setFooterOpen(id: string, open: boolean): void {
    this.#s.footers = { ...this.#s.footers, [id]: open };
  }

  get panel(): boolean {
    return this.#s.panel;
  }
  set panel(on: boolean) {
    this.#s.panel = on;
  }
  get panelOnLog(): boolean {
    return this.#s.panelOnLog;
  }
  set panelOnLog(on: boolean) {
    this.#s.panelOnLog = on;
  }
  get place(): PanelPlace {
    return this.#s.place;
  }
  set place(p: PanelPlace) {
    this.#s.place = p;
  }

  get keyOpen(): boolean {
    return this.#s.keyOpen;
  }
  set keyOpen(open: boolean) {
    this.#s.keyOpen = open;
  }
  get keySpot(): KeySpot | null {
    return this.#s.keySpot;
  }
  set keySpot(spot: KeySpot | null) {
    this.#s.keySpot = spot;
  }
}

export const layout = new LayoutPrefs();
