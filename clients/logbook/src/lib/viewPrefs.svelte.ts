import type { ActivityFilter, NeedFilter, StationSort } from "@shacksuite/ui";

/** How a list of spots or decodes is shown. */
export interface ListView {
  /** Rows, or a card for each station. */
  layout: "table" | "cards";
  /** Compact rows fit about twice as many on screen. */
  compact: boolean;
  /** How the cards are ordered. */
  sort: StationSort;
  /** Which stations to show, by what they would add. Applies to rows and cards alike. */
  show: NeedFilter;
  /** Which stations to show, by what they are doing (decodes only). */
  activity: ActivityFilter;
  /** Band and mode chips chosen (none: all). */
  bands: string[];
  modes: string[];
  /** A callsign or pattern. */
  call: string;
  /** How far back to show, in minutes. */
  maxAge: number;
}

const DEFAULTS: ListView = {
  layout: "table",
  compact: false,
  sort: "need",
  show: "all",
  activity: "any",
  bands: [],
  modes: [],
  call: "",
  maxAge: 60,
};
const strings = (v: unknown): string[] | null =>
  Array.isArray(v) && v.every((x) => typeof x === "string") ? (v as string[]) : null;
const SHOWS: NeedFilter[] = ["all", "needed", "country", "atno", "unconfirmed"];
const ACTIVITIES: ActivityFilter[] = ["any", "free", "cq"];

/** A list view and its filters, remembered on this computer, one per screen (`wsjtx`,
 *  `cluster`), so they survive leaving the screen, restarting the program and updates. */
export class ListViewPrefs {
  layout = $state<ListView["layout"]>(DEFAULTS.layout);
  compact = $state(DEFAULTS.compact);
  sort = $state<StationSort>(DEFAULTS.sort);
  show = $state<NeedFilter>(DEFAULTS.show);
  activity = $state<ActivityFilter>(DEFAULTS.activity);
  bands = $state<string[]>(DEFAULTS.bands);
  modes = $state<string[]>(DEFAULTS.modes);
  call = $state(DEFAULTS.call);
  maxAge = $state(DEFAULTS.maxAge);
  readonly #key: string;

  constructor(screen: string, defaultSort: StationSort = DEFAULTS.sort) {
    this.#key = `shacksuite.view.${screen}`;
    this.sort = defaultSort;
    try {
      const saved = JSON.parse(localStorage.getItem(this.#key) ?? "null") as
        | (Partial<ListView> & { callableOnly?: boolean })
        | null;
      if (saved?.layout === "table" || saved?.layout === "cards") this.layout = saved.layout;
      if (typeof saved?.compact === "boolean") this.compact = saved.compact;
      if (typeof saved?.sort === "string") this.sort = saved.sort;
      if (saved?.show && SHOWS.includes(saved.show)) this.show = saved.show;
      if (saved?.activity && ACTIVITIES.includes(saved.activity)) this.activity = saved.activity;
      // Earlier versions had a "free to call only" tick box on the cards.
      else if (saved?.callableOnly) this.activity = "free";
      this.bands = strings(saved?.bands) ?? DEFAULTS.bands;
      this.modes = strings(saved?.modes) ?? DEFAULTS.modes;
      if (typeof saved?.call === "string") this.call = saved.call;
      if (typeof saved?.maxAge === "number" && saved.maxAge > 0 && saved.maxAge <= 10_080) this.maxAge = saved.maxAge;
    } catch {
      // Nothing saved, or storage unavailable: use the defaults.
    }
    $effect.root(() => {
      $effect(() => {
        const view: ListView = {
          layout: this.layout,
          compact: this.compact,
          sort: this.sort,
          show: this.show,
          activity: this.activity,
          bands: this.bands,
          modes: this.modes,
          call: this.call,
          maxAge: this.maxAge,
        };
        try {
          localStorage.setItem(this.#key, JSON.stringify(view));
        } catch {
          // Not saved; it still applies until the app is closed.
        }
      });
    });
  }
}

const screens = new Map<string, ListViewPrefs>();

/** The one set of view choices for a screen, made the first time the screen opens. */
export function listViewPrefs(screen: string, defaultSort: StationSort = DEFAULTS.sort): ListViewPrefs {
  let prefs = screens.get(screen);
  if (!prefs) {
    prefs = new ListViewPrefs(screen, defaultSort);
    screens.set(screen, prefs);
  }
  return prefs;
}
