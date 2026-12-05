// Map preferences: where the map is centred when it opens, which layers are shown, and what
// is plotted on it.
// These are display choices for this computer, so like the server address they are kept in
// the webview's local storage rather than on the server.

import type { PathSource } from "@shacksuite/ui";

const KEY = "shacksuite.map";

/** Where the map is centred when it opens. */
export type DefaultCentre =
  /** On the station's longitude, from the grid square in Settings. */
  | { kind: "station" }
  /** On a fixed longitude chosen by the user. */
  | { kind: "longitude"; lon: number };

export interface MapLayers {
  /** Night shading, twilight bands and the greyline. */
  greyline: boolean;
  /** Maidenhead grid squares. */
  grid: boolean;
  /** Distance rings around the station. */
  rings: boolean;
  /** Great-circle paths from the station to cluster spots and stations heard. */
  paths: boolean;
}

/** What is plotted. Any combination can be shown at once. */
export interface MapSources {
  /** Recent DX cluster spots. */
  cluster: boolean;
  /** Stations WSJT-X has decoded recently. */
  wsjtx: boolean;
  /** Stations in the log. */
  log: boolean;
  /** Stations that reported hearing this one to PSK Reporter. */
  pskreporter: boolean;
}

/** Which PSK Reporter reports are plotted. */
export interface PskView {
  /** One band, or every band when empty. */
  band: string;
  /** How far back, in minutes (15 to 120). */
  minutes: number;
}

export const PSK_MINUTES = [15, 30, 60, 120] as const;

/** What the map is shaded by: worked and confirmed DXCC entities, zones, states and
 *  provinces, grid squares, or islands. */
export type ShadeKind = "none" | "dxcc" | "cq" | "itu" | "regions" | "squares" | "islands";
export const SHADE_KINDS: ShadeKind[] = ["none", "dxcc", "cq", "itu", "regions", "squares", "islands"];

/** The shading, and which QSOs it counts: one band or all (empty), and a mode group
 *  (`cw`, `phone`, `digital`), a mode as logged (`FT8`) or all (empty). */
export interface ShadeView {
  kind: ShadeKind;
  band: string;
  mode: string;
}

/** The propagation layer: off, what stations are hearing now, or what the log worked at
 *  this hour and season in past years. */
export type PropMode = "off" | "live" | "log";

/** What the propagation layer shows: which bands (none for all), how far back reports
 *  count (minutes) and which sources (none for all). */
export interface PropView {
  mode: PropMode;
  bands: string[];
  minutes: number;
  sources: PathSource[];
}

export const PROP_MINUTES = [15, 30, 60, 120, 180] as const;

/** Where the map's controls go: above it, or down the left side, which leaves a wide
 *  screen more height for the map. */
export type ControlsPlace = "top" | "side";

interface Stored {
  controls: ControlsPlace;
  centre: DefaultCentre;
  layers: MapLayers;
  sources: MapSources;
  psk: PskView;
  shade: ShadeView;
  prop: PropView;
}

const DEFAULTS: Stored = {
  controls: "top",
  centre: { kind: "station" },
  layers: { greyline: true, grid: false, rings: false, paths: true },
  sources: { cluster: true, wsjtx: false, log: false, pskreporter: false },
  psk: { band: "", minutes: 30 },
  shade: { kind: "none", band: "", mode: "" },
  prop: { mode: "off", bands: [], minutes: 30, sources: [] },
};

const SOURCES: PathSource[] = ["cluster", "wsjtx", "pskreporter"];

function loadProp(raw: Partial<PropView> | undefined): PropView {
  const mode: PropMode = raw?.mode === "live" || raw?.mode === "log" ? raw.mode : "off";
  const bands = Array.isArray(raw?.bands) ? raw.bands.filter((b): b is string => typeof b === "string") : [];
  const minutes = (PROP_MINUTES as readonly number[]).includes(raw?.minutes ?? 0) ? raw!.minutes! : 30;
  const sources = Array.isArray(raw?.sources) ? raw.sources.filter((s) => SOURCES.includes(s)) : [];
  return { mode, bands, minutes, sources };
}

function load(): Stored {
  try {
    const raw = localStorage.getItem(KEY);
    if (!raw) return structuredClone(DEFAULTS);
    const parsed = JSON.parse(raw) as Partial<Stored> & { layers?: { spots?: boolean } };
    const centre =
      parsed.centre?.kind === "longitude" && Number.isFinite(parsed.centre.lon)
        ? { kind: "longitude" as const, lon: parsed.centre.lon }
        : { kind: "station" as const };
    // The first version had a single "spots" layer, which is now the cluster source.
    const { spots, ...layers } = parsed.layers ?? {};
    const sources = { ...DEFAULTS.sources, ...(spots === undefined ? {} : { cluster: spots }), ...parsed.sources };
    const psk = {
      band: typeof parsed.psk?.band === "string" ? parsed.psk.band : DEFAULTS.psk.band,
      minutes: (PSK_MINUTES as readonly number[]).includes(parsed.psk?.minutes ?? 0)
        ? parsed.psk!.minutes
        : DEFAULTS.psk.minutes,
    };
    const controls: ControlsPlace = parsed.controls === "side" ? "side" : "top";
    const shade: ShadeView = {
      kind: SHADE_KINDS.includes(parsed.shade?.kind as ShadeKind) ? (parsed.shade!.kind as ShadeKind) : "none",
      band: typeof parsed.shade?.band === "string" ? parsed.shade.band : "",
      mode: typeof parsed.shade?.mode === "string" ? parsed.shade.mode : "",
    };
    return { controls, centre, layers: { ...DEFAULTS.layers, ...layers }, sources, psk, shade, prop: loadProp(parsed.prop) };
  } catch {
    return structuredClone(DEFAULTS);
  }
}

class MapPrefs {
  #initial = load();
  controls = $state<ControlsPlace>(this.#initial.controls);
  centre = $state<DefaultCentre>(this.#initial.centre);
  layers = $state<MapLayers>(this.#initial.layers);
  sources = $state<MapSources>(this.#initial.sources);
  psk = $state<PskView>(this.#initial.psk);
  shade = $state<ShadeView>(this.#initial.shade);
  prop = $state<PropView>(this.#initial.prop);

  save(): void {
    try {
      const stored: Stored = {
        controls: this.controls,
        centre: this.centre,
        layers: this.layers,
        sources: this.sources,
        psk: this.psk,
        shade: this.shade,
        prop: this.prop,
      };
      localStorage.setItem(KEY, JSON.stringify(stored));
    } catch {
      // Storage unavailable: the choice lasts until the app closes.
    }
  }

  setControls(place: ControlsPlace): void {
    this.controls = place;
    this.save();
  }

  setCentre(centre: DefaultCentre): void {
    this.centre = centre;
    this.save();
  }

  toggle(layer: keyof MapLayers): void {
    this.layers[layer] = !this.layers[layer];
    this.save();
  }

  setPsk(view: Partial<PskView>): void {
    this.psk = { ...this.psk, ...view };
    this.save();
  }

  setShade(view: Partial<ShadeView>): void {
    this.shade = { ...this.shade, ...view };
    this.save();
  }

  setProp(view: Partial<PropView>): void {
    this.prop = { ...this.prop, ...view };
    this.save();
  }

  toggleSource(source: keyof MapSources): void {
    this.sources[source] = !this.sources[source];
    this.save();
  }
}

export const mapPrefs = new MapPrefs();
