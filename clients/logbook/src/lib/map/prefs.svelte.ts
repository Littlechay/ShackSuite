// Map preferences: where the map is centred when it opens, which layers are shown, and what
// is plotted on it.
// These are display choices for this computer, so like the server address they are kept in
// the webview's local storage rather than on the server.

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

interface Stored {
  centre: DefaultCentre;
  layers: MapLayers;
  sources: MapSources;
  psk: PskView;
}

const DEFAULTS: Stored = {
  centre: { kind: "station" },
  layers: { greyline: true, grid: false, rings: false, paths: true },
  sources: { cluster: true, wsjtx: false, log: false, pskreporter: false },
  psk: { band: "", minutes: 30 },
};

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
    return { centre, layers: { ...DEFAULTS.layers, ...layers }, sources, psk };
  } catch {
    return structuredClone(DEFAULTS);
  }
}

class MapPrefs {
  #initial = load();
  centre = $state<DefaultCentre>(this.#initial.centre);
  layers = $state<MapLayers>(this.#initial.layers);
  sources = $state<MapSources>(this.#initial.sources);
  psk = $state<PskView>(this.#initial.psk);

  save(): void {
    try {
      const stored: Stored = { centre: this.centre, layers: this.layers, sources: this.sources, psk: this.psk };
      localStorage.setItem(KEY, JSON.stringify(stored));
    } catch {
      // Storage unavailable: the choice lasts until the app closes.
    }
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

  toggleSource(source: keyof MapSources): void {
    this.sources[source] = !this.sources[source];
    this.save();
  }
}

export const mapPrefs = new MapPrefs();
