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
  /** Maidenhead grid lines, at the levels chosen in `GridLines`. */
  grid: boolean;
  /** Distance rings around the station. */
  rings: boolean;
  /** Great-circle paths from the station to cluster spots and stations heard. */
  paths: boolean;
  /** NOAA's aurora forecast: where aurora may be seen in the next half hour or so. */
  aurora: boolean;
  /** The MUF for a 3000 km hop, from the built-in model and ionosondes, as lines at the
   *  bottom of each band. */
  muf: boolean;
  /** NOAA's D-region absorption map: where flares and proton events are eating HF. */
  drap: boolean;
  /** Ionosondes and their latest foF2. */
  ionosondes: boolean;
  /** With the forecast shown for now: live reports set against it. */
  reports: boolean;
}

/** Which Maidenhead grid lines are drawn with the Grid layer on, and whether they are labelled.
 *  Each level is drawn only once the map is zoomed in far enough for it to be seen. The
 *  shading of grid squares worked doesn't draw any lines of its own. */
export interface GridLines {
  /** Fields: two characters, 20° × 10° (`RE`). */
  fields: boolean;
  /** Squares: four characters, 2° × 1° (`RE78`). */
  squares: boolean;
  /** Subsquares: six characters, 5′ × 2.5′ (`RE78ir`). */
  subsquares: boolean;
  /** Each square named, at the finest level chosen that there is room for. */
  labels: boolean;
}

/** Names written on the map. Each is optional and they can be combined. */
export interface MapLabels {
  /** Country names (Natural Earth). */
  countries: boolean;
  /** DXCC entity names. */
  entities: boolean;
  /** Each DXCC entity's primary prefix. */
  prefixes: boolean;
  /** The equator, the tropics and the Arctic and Antarctic circles. */
  parallels: boolean;
  /** CQ zone boundaries and numbers. */
  cqZones: boolean;
  /** ITU zone boundaries and numbers. */
  ituZones: boolean;
  /** IARU (ITU) region boundaries and numbers. */
  iaruRegions: boolean;
  /** The continents, as hams count them (NA, SA, EU, AF, AS, OC, AN). */
  continents: boolean;
  /** US state, Canadian province, Australian state and Japanese prefecture codes, and
   *  their borders. */
  states: boolean;
  /** The magnetic dip equator, from IGRF-14 for the date. */
  magneticEquator: boolean;
  /** The International Date Line. */
  dateLine: boolean;
  /** The point on the far side of the world from the station. */
  antipode: boolean;
  /** Latitude and longitude figures round the edge of the flat map. */
  coordinates: boolean;
}

/** Mercator (the familiar flat map), or azimuthal equidistant centred on the station. */
export type Projection = "mercator" | "azimuthal";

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
  /** No longer used: the map filter's band applies to PSK Reporter too. Kept so settings
   *  saved by older versions still load. */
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
  /** Count QSOs on the map filter's band and mode instead of the band and mode here. */
  follow: boolean;
}

/** The filter on what is plotted: one band or all (empty), one mode or mode group or all
 *  (empty), as the shading's. With `followRadio` on, the band and mode are the radio's
 *  (or WSJT-X's) while it is connected, and these are kept for when it isn't. */
export interface MapFilter {
  band: string;
  mode: string;
  followRadio: boolean;
}

/** How stations heard by WSJT-X are plotted. */
export interface WsjtxView {
  /** Forget the stations heard when WSJT-X changes band, rather than leaving the last band's
   *  stations on the map until they age out. */
  clearOnBandChange: boolean;
}

/** The control cards that fold (the filter is always shown). */
export type MapCardId = "shade" | "prop" | "layers" | "labels";
export const MAP_CARDS: MapCardId[] = ["shade", "prop", "layers", "labels"];

/** The propagation layer: off, what stations are hearing now, what the log worked at this
 *  hour and season in past years, or the built-in model's forecast for one band, set
 *  against what stations near you are being heard. */
export type PropMode = "off" | "live" | "log" | "forecast";

/** The kinds of signal the forecast allows for. */
export type ForecastSignal = "ssb" | "cw" | "ft8";
export const FORECAST_SIGNALS: ForecastSignal[] = ["ssb", "cw", "ft8"];
/** How far ahead the forecast can be shown, in hours. */
export const FORECAST_HOURS = [0, 1, 2, 3, 6, 12] as const;

/** What the propagation layer shows: which bands (none for all), how far back reports
 *  count (minutes) and which sources (none for all). */
export interface PropView {
  mode: PropMode;
  bands: string[];
  minutes: number;
  sources: PathSource[];
  /** The forecast: one band, a kind of signal, and how many hours ahead. */
  forecastBand: string;
  signal: ForecastSignal;
  hours: number;
  /** Take the band (and, for the forecast, the kind of signal) from the map filter. */
  follow: boolean;
}

export const PROP_MINUTES = [15, 30, 60, 120, 180] as const;

/** Where the map's controls go: above it, or down the left side, which leaves a wide
 *  screen more height for the map. */
export type ControlsPlace = "top" | "side";

interface Stored {
  projection: Projection;
  controls: ControlsPlace;
  centre: DefaultCentre;
  layers: MapLayers;
  grid: GridLines;
  labels: MapLabels;
  sources: MapSources;
  psk: PskView;
  shade: ShadeView;
  prop: PropView;
  filter: MapFilter;
  wsjtx: WsjtxView;
  /** Which cards are open down the side. */
  cards: Record<MapCardId, boolean>;
}

const DEFAULTS: Stored = {
  projection: "mercator",
  controls: "top",
  centre: { kind: "station" },
  layers: {
    greyline: true,
    grid: false,
    rings: false,
    paths: true,
    aurora: false,
    muf: false,
    drap: false,
    ionosondes: false,
    reports: true,
  },
  // All grid levels and their labels, as the Grid layer drew before they could be chosen.
  grid: { fields: true, squares: true, subsquares: true, labels: true },
  labels: {
    countries: false,
    entities: false,
    prefixes: false,
    parallels: false,
    cqZones: false,
    ituZones: false,
    iaruRegions: false,
    continents: false,
    states: false,
    magneticEquator: false,
    dateLine: false,
    antipode: false,
    coordinates: false,
  },
  sources: { cluster: true, wsjtx: false, log: false, pskreporter: false },
  psk: { band: "", minutes: 30 },
  shade: { kind: "none", band: "", mode: "", follow: true },
  prop: { mode: "off", bands: [], minutes: 30, sources: [], forecastBand: "20m", signal: "ssb", hours: 0, follow: true },
  filter: { band: "", mode: "", followRadio: false },
  wsjtx: { clearOnBandChange: true },
  cards: { shade: true, prop: true, layers: false, labels: false },
};

const SOURCES: PathSource[] = ["cluster", "wsjtx", "pskreporter"];

const FORECAST_BAND_LIST = ["160m", "80m", "60m", "40m", "30m", "20m", "17m", "15m", "12m", "10m", "6m"];

function loadProp(raw: Partial<PropView> | undefined): PropView {
  const mode: PropMode =
    raw?.mode === "live" || raw?.mode === "log" || raw?.mode === "forecast" ? raw.mode : "off";
  const forecastBand =
    typeof raw?.forecastBand === "string" && FORECAST_BAND_LIST.includes(raw.forecastBand) ? raw.forecastBand : "20m";
  const signal: ForecastSignal = FORECAST_SIGNALS.includes(raw?.signal as ForecastSignal)
    ? (raw!.signal as ForecastSignal)
    : "ssb";
  const hours = (FORECAST_HOURS as readonly number[]).includes(raw?.hours ?? -1) ? raw!.hours! : 0;
  const bands = Array.isArray(raw?.bands) ? raw.bands.filter((b): b is string => typeof b === "string") : [];
  const minutes = (PROP_MINUTES as readonly number[]).includes(raw?.minutes ?? 0) ? raw!.minutes! : 30;
  const sources = Array.isArray(raw?.sources) ? raw.sources.filter((s) => SOURCES.includes(s)) : [];
  // Settings saved before the filter keep their own bands until switched over.
  const follow = typeof raw?.follow === "boolean" ? raw.follow : raw === undefined;
  return { mode, bands, minutes, sources, forecastBand, signal, hours, follow };
}

/** Booleans from storage, by the defaults' keys, ignoring anything else. */
function flags<T extends object>(defaults: T, raw: unknown): T {
  const out = { ...defaults };
  if (raw && typeof raw === "object") {
    for (const key of Object.keys(defaults) as (keyof T)[]) {
      const v = (raw as Record<string, unknown>)[key as string];
      if (typeof v === "boolean") (out as Record<keyof T, unknown>)[key] = v;
    }
  }
  return out;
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
      // Settings saved before the filter keep their own band and mode until switched over.
      follow: typeof parsed.shade?.follow === "boolean" ? parsed.shade.follow : parsed.shade === undefined,
    };
    const filter: MapFilter = {
      band: typeof parsed.filter?.band === "string" ? parsed.filter.band : "",
      mode: typeof parsed.filter?.mode === "string" ? parsed.filter.mode : "",
      followRadio: parsed.filter?.followRadio === true,
    };
    const projection: Projection = parsed.projection === "azimuthal" ? "azimuthal" : "mercator";
    return {
      projection,
      controls,
      centre,
      layers: { ...DEFAULTS.layers, ...layers },
      grid: flags(DEFAULTS.grid, parsed.grid),
      labels: flags(DEFAULTS.labels, parsed.labels),
      sources,
      psk,
      shade,
      prop: loadProp(parsed.prop),
      filter,
      wsjtx: { clearOnBandChange: parsed.wsjtx?.clearOnBandChange !== false },
      cards: flags(DEFAULTS.cards, parsed.cards),
    };
  } catch {
    return structuredClone(DEFAULTS);
  }
}

class MapPrefs {
  #initial = load();
  projection = $state<Projection>(this.#initial.projection);
  controls = $state<ControlsPlace>(this.#initial.controls);
  centre = $state<DefaultCentre>(this.#initial.centre);
  layers = $state<MapLayers>(this.#initial.layers);
  grid = $state<GridLines>(this.#initial.grid);
  labels = $state<MapLabels>(this.#initial.labels);
  sources = $state<MapSources>(this.#initial.sources);
  psk = $state<PskView>(this.#initial.psk);
  shade = $state<ShadeView>(this.#initial.shade);
  prop = $state<PropView>(this.#initial.prop);
  filter = $state<MapFilter>(this.#initial.filter);
  wsjtx = $state<WsjtxView>(this.#initial.wsjtx);
  cards = $state<Record<MapCardId, boolean>>(this.#initial.cards);

  save(): void {
    try {
      const stored: Stored = {
        projection: this.projection,
        controls: this.controls,
        centre: this.centre,
        layers: this.layers,
        grid: this.grid,
        labels: this.labels,
        sources: this.sources,
        psk: this.psk,
        shade: this.shade,
        prop: this.prop,
        filter: this.filter,
        wsjtx: this.wsjtx,
        cards: this.cards,
      };
      localStorage.setItem(KEY, JSON.stringify(stored));
    } catch {
      // Storage unavailable: the choice lasts until the app closes.
    }
  }

  setProjection(projection: Projection): void {
    this.projection = projection;
    this.save();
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

  toggleGrid(level: keyof GridLines): void {
    this.grid[level] = !this.grid[level];
    this.save();
  }

  toggleLabel(kind: keyof MapLabels): void {
    this.labels[kind] = !this.labels[kind];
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

  setFilter(view: Partial<MapFilter>): void {
    this.filter = { ...this.filter, ...view };
    this.save();
  }

  setWsjtx(view: Partial<WsjtxView>): void {
    this.wsjtx = { ...this.wsjtx, ...view };
    this.save();
  }

  setCard(card: MapCardId, open: boolean): void {
    this.cards[card] = open;
    this.save();
  }

  toggleSource(source: keyof MapSources): void {
    this.sources[source] = !this.sources[source];
    this.save();
  }
}

export const mapPrefs = new MapPrefs();
