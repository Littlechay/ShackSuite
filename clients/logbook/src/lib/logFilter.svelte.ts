import {
  parseLogSearch,
  utcDate,
  type QslCondition,
  type QsoFilter,
  type QsoSort,
} from "@shacksuite/ui";

const KEY = "shacksuite.logFilter";
const VIEWS_KEY = "shacksuite.logViews";

/** The date choices on the filter bar. */
export type DateRange = "" | "today" | "yesterday" | "7d" | "30d" | "year" | "custom";

export const DATE_LABEL: Record<DateRange, string> = {
  "": "Any date",
  today: "Today (UTC)",
  yesterday: "Yesterday",
  "7d": "Last 7 days",
  "30d": "Last 30 days",
  year: "This year",
  custom: "Between dates…",
};

/** Everything that decides which QSOs the Log shows, as saved for a view. */
export interface FilterState {
  search: string;
  bands: string[];
  modes: string[];
  range: DateRange;
  from: string;
  to: string;
  /** "", "yes" or "no". */
  confirmed: "" | "yes" | "no";
  qsl: QslCondition[];
  /** Only QSOs that would be a new confirmation: of the country, or of the country on the band. */
  need: "" | "entity" | "band";
  sort: QsoSort;
  dir: "asc" | "desc";
}

export const EMPTY: FilterState = {
  search: "",
  bands: [],
  modes: [],
  range: "",
  from: "",
  to: "",
  confirmed: "",
  qsl: [],
  need: "",
  sort: "date",
  dir: "desc",
};

/** A view in the Log's left-hand list: a filter with a name. */
export interface LogViewDef {
  id: string;
  label: string;
  hint: string;
  filter: FilterState;
  /** Built in (can't be renamed or removed). */
  builtIn?: boolean;
}

function view(id: string, label: string, hint: string, filter: Partial<FilterState>): LogViewDef {
  return { id, label, hint, filter: { ...EMPTY, ...filter }, builtIn: true };
}

/** The views every log has. */
export const BUILT_IN_VIEWS: LogViewDef[] = [
  view("all", "All QSOs", "The whole log, newest first", {}),
  view("today", "Today", "Today's QSOs (UTC): the day's run", { range: "today" }),
  view("week", "Last 7 days", "The last week's QSOs", { range: "7d" }),
  view("unconfirmed", "Unconfirmed", "Not confirmed by any source you count", { confirmed: "no" }),
  view("lotw-waiting", "LoTW: waiting", "Uploaded to LoTW and not yet confirmed there", {
    qsl: ["lotw:sent", "lotw:not_rcvd"],
  }),
  view("lotw-upload", "LoTW: not uploaded", "Not yet sent to LoTW", { qsl: ["lotw:not_sent"] }),
  view("cards-to-send", "Cards to send", "Card requested by the other station, or queued", {
    qsl: ["card:to_send"],
  }),
  view("cards-out", "Cards out", "Card sent, none back yet", { qsl: ["card:sent", "card:not_rcvd"] }),
  view(
    "cards-to-ask",
    "Cards to ask for",
    "In the other station's Club Log log, no card and none asked for, and a country not confirmed yet: worth a card through their OQRS",
    { qsl: ["clublog:rcvd", "card:not_asked"], need: "entity" },
  ),
  view("confirmed", "Confirmed", "Confirmed by a source you count", { confirmed: "yes" }),
];

function addDays(date: string, days: number): string {
  const d = new Date(`${date}T00:00:00Z`);
  d.setUTCDate(d.getUTCDate() + days);
  return d.toISOString().slice(0, 10);
}

/** The dates a range stands for, today being `today`. */
export function rangeDates(s: Pick<FilterState, "range" | "from" | "to">, today: string): { from: string; to: string } {
  switch (s.range) {
    case "today":
      return { from: today, to: today };
    case "yesterday": {
      const y = addDays(today, -1);
      return { from: y, to: y };
    }
    case "7d":
      return { from: addDays(today, -6), to: "" };
    case "30d":
      return { from: addDays(today, -29), to: "" };
    case "year":
      return { from: `${today.slice(0, 4)}-01-01`, to: "" };
    case "custom":
      return { from: s.from, to: s.to };
    default:
      return { from: "", to: "" };
  }
}

/** The API filter for a saved state. */
export function toQsoFilter(s: FilterState, today = utcDate()): QsoFilter {
  const parsed = parseLogSearch(s.search);
  const { from, to } = rangeDates(s, today);
  const qsl = [...new Set([...s.qsl, ...parsed.qsl])];
  return {
    call: parsed.call ?? "",
    bands: [...new Set([...s.bands, ...parsed.bands])],
    modes: [...new Set([...s.modes, ...parsed.modes])],
    from: parsed.from ?? from,
    to: parsed.to ?? to,
    country: parsed.country ?? "",
    confirmed: s.confirmed === "" ? null : s.confirmed === "yes",
    text: parsed.text ?? "",
    qsl,
    need: s.need || null,
    sort: s.sort,
    dir: s.dir,
  };
}

function same(a: FilterState, b: FilterState): boolean {
  const pick = ({ sort: _s, dir: _d, ...rest }: FilterState) => JSON.stringify(rest);
  return pick(a) === pick(b);
}

function read(raw: unknown): FilterState {
  const saved = (raw && typeof raw === "object" ? raw : {}) as Record<string, unknown>;
  const text = (k: string) => (typeof saved[k] === "string" ? (saved[k] as string) : "");
  const list = (k: string) =>
    Array.isArray(saved[k]) ? (saved[k] as unknown[]).filter((v): v is string => typeof v === "string") : [];
  // Filters saved by the older Log (one band, one mode, a callsign box) carry over.
  const oldCall = text("call");
  const oldText = text("text");
  const oldCountry = text("country");
  const search =
    text("search") ||
    [oldCall, oldText, oldCountry ? `country:${oldCountry.replace(/\s+/g, "_")}` : ""].filter(Boolean).join(" ");
  const c = text("confirmed");
  const range = text("range") as DateRange;
  const from = text("from");
  const to = text("to");
  return {
    search,
    bands: list("bands").length ? list("bands") : text("band") ? [text("band")] : [],
    modes: list("modes").length ? list("modes") : text("mode") ? [text("mode")] : [],
    range: range in DATE_LABEL ? range : from || to ? "custom" : "",
    from,
    to,
    confirmed: c === "yes" || c === "no" ? c : "",
    qsl: list("qsl") as QslCondition[],
    need: text("need") === "entity" || text("need") === "band" ? (text("need") as "entity" | "band") : "",
    sort: (text("sort") || "date") as QsoSort,
    dir: text("dir") === "asc" ? "asc" : "desc",
  };
}

/** The Log's filters and views, remembered on this computer. */
class LogFilter {
  s = $state<FilterState>({ ...EMPTY });
  /** Views the operator saved. */
  saved = $state<LogViewDef[]>([]);

  constructor() {
    try {
      this.s = read(JSON.parse(localStorage.getItem(KEY) ?? "null"));
      const views = JSON.parse(localStorage.getItem(VIEWS_KEY) ?? "[]") as unknown;
      if (Array.isArray(views)) {
        this.saved = views
          .filter((v): v is LogViewDef => !!v && typeof v === "object" && typeof v.id === "string")
          .map((v) => ({ id: v.id, label: String(v.label), hint: "Your view", filter: read(v.filter) }));
      }
    } catch {
      // Nothing saved, or storage unavailable.
    }
    $effect.root(() => {
      $effect(() => {
        const json = JSON.stringify(this.s);
        const views = JSON.stringify(this.saved.map((v) => ({ id: v.id, label: v.label, filter: v.filter })));
        try {
          localStorage.setItem(KEY, json);
          localStorage.setItem(VIEWS_KEY, views);
        } catch {
          // Not saved; it still applies until the program is closed.
        }
      });
    });
  }

  /** The filter as the API takes it. */
  get value(): QsoFilter {
    return toQsoFilter(this.s);
  }

  get views(): LogViewDef[] {
    return [...BUILT_IN_VIEWS, ...this.saved];
  }

  /** The view the filters match, if any. */
  get current(): LogViewDef | undefined {
    return this.views.find((v) => same(v.filter, this.s));
  }

  /** Whether anything narrows the log. */
  get active(): boolean {
    return !same(this.s, EMPTY);
  }

  show(v: LogViewDef): void {
    this.s = { ...v.filter, sort: this.s.sort, dir: this.s.dir };
  }

  clear(): void {
    this.s = { ...EMPTY, sort: this.s.sort, dir: this.s.dir };
  }

  saveView(label: string): void {
    const name = label.trim();
    if (!name) return;
    const existing = this.saved.find((v) => v.label.toLowerCase() === name.toLowerCase());
    const filter = { ...this.s, sort: "date" as QsoSort, dir: "desc" as const };
    if (existing) {
      this.saved = this.saved.map((v) => (v === existing ? { ...v, filter } : v));
    } else {
      this.saved = [...this.saved, { id: `user-${Date.now()}`, label: name, hint: "Your view", filter }];
    }
  }

  removeView(id: string): void {
    this.saved = this.saved.filter((v) => v.id !== id);
  }

  sortBy(column: QsoSort): void {
    if (this.s.sort === column) this.s.dir = this.s.dir === "desc" ? "asc" : "desc";
    else {
      this.s.sort = column;
      this.s.dir = column === "date" ? "desc" : "asc";
    }
  }

  toggle(list: "bands" | "modes", value: string): void {
    const cur = this.s[list];
    this.s[list] = cur.includes(value) ? cur.filter((v) => v !== value) : [...cur, value];
  }
}

export const logFilter = new LogFilter();
