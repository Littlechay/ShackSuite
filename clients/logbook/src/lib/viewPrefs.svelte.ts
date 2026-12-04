import type { StationSort } from "@shacksuite/ui";

/** How a list of spots or decodes is shown. */
export interface ListView {
  /** Rows, or a card for each station. */
  layout: "table" | "cards";
  /** Compact rows fit about twice as many on screen. */
  compact: boolean;
  /** How the cards are ordered. */
  sort: StationSort;
  /** Cards for stations that can be called now only (calling CQ, signing off, calling you). */
  callableOnly: boolean;
}

const DEFAULTS: ListView = { layout: "table", compact: false, sort: "need", callableOnly: false };

/** A list view remembered in this browser, one per screen (`wsjtx`, `cluster`). */
export class ListViewPrefs {
  layout = $state<ListView["layout"]>(DEFAULTS.layout);
  compact = $state(DEFAULTS.compact);
  sort = $state<StationSort>(DEFAULTS.sort);
  callableOnly = $state(DEFAULTS.callableOnly);
  readonly #key: string;

  constructor(screen: string, defaultSort: StationSort = DEFAULTS.sort) {
    this.#key = `shacksuite.view.${screen}`;
    this.sort = defaultSort;
    try {
      const saved = JSON.parse(localStorage.getItem(this.#key) ?? "null") as Partial<ListView> | null;
      if (saved?.layout === "table" || saved?.layout === "cards") this.layout = saved.layout;
      if (typeof saved?.compact === "boolean") this.compact = saved.compact;
      if (typeof saved?.sort === "string") this.sort = saved.sort;
      if (typeof saved?.callableOnly === "boolean") this.callableOnly = saved.callableOnly;
    } catch {
      // Nothing saved, or storage unavailable: use the defaults.
    }
    $effect.root(() => {
      $effect(() => {
        const view: ListView = {
          layout: this.layout,
          compact: this.compact,
          sort: this.sort,
          callableOnly: this.callableOnly,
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
