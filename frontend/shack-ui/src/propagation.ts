import type { PathSource, SolarIndices } from "./api";

/** Bands the propagation layer offers, long to short: the order of the colour key. */
export const PROP_BANDS: readonly string[] = [
  "160m", "80m", "60m", "40m", "30m", "20m", "17m", "15m", "12m", "10m", "6m", "2m",
];

export const PROP_SOURCES: readonly PathSource[] = ["cluster", "wsjtx", "pskreporter"];

/** Windows offered for how far back reports count, in minutes. */
export const PROP_WINDOWS: readonly number[] = [15, 30, 60, 120, 180];

/** Reports newer than this are drawn as current links between the two stations. */
export const LINK_SECONDS = 180;

/** How strong a report was, 0.2 to 1: −25 dB or weaker counts least, +15 dB or stronger most.
 *  A report with no strength counts in the middle. */
export function snrWeight(snr: number | null | undefined): number {
  if (snr === null || snr === undefined || !Number.isFinite(snr)) return 0.55;
  const x = Math.min(1, Math.max(0, (snr + 25) / 40));
  return 0.2 + 0.8 * x;
}

/** How fresh a report is, 1 when new down to 0 at the end of the window. */
export function ageWeight(ageSeconds: number, windowMinutes: number): number {
  const span = Math.max(60, windowMinutes * 60);
  const f = Math.min(1, Math.max(0, ageSeconds / span));
  return 1 - f;
}

/** The heat a reported path adds at each end, 0 to 1. */
export function pathIntensity(snr: number | null | undefined, ageSeconds: number, windowMinutes: number): number {
  return snrWeight(snr) * ageWeight(ageSeconds, windowMinutes);
}

/** The heat a square worked in past years adds: more QSOs and more years count for more,
 *  levelling off so one busy contest doesn't swamp the map. */
export function seasonIntensity(qsos: number, years: number): number {
  const q = 1 - Math.exp(-Math.max(0, qsos) / 4);
  const y = Math.min(1, Math.max(1, years) / 3);
  return Math.min(1, 0.25 + 0.75 * q * (0.6 + 0.4 * y));
}

/** One item in the line of sun indices. `warn` marks a value that hurts HF. */
export interface SunPart {
  label: string;
  value: string;
  title: string;
  warn: boolean;
}

/** The sun indices as short labelled values, in the order shown. Missing values are left out. */
export function sunParts(s: SolarIndices | null | undefined): SunPart[] {
  if (!s) return [];
  const parts: SunPart[] = [];
  if (s.sfi != null) {
    parts.push({ label: "SFI", value: String(Math.round(s.sfi)), title: "Solar flux at 10.7 cm (sfu): higher opens the higher bands", warn: false });
  }
  if (s.ssn != null) {
    parts.push({ label: "SSN", value: String(Math.round(s.ssn)), title: "Sunspot number (SWPC observed)", warn: false });
  }
  if (s.a != null) {
    parts.push({ label: "A", value: String(Math.round(s.a)), title: "Planetary A index, last 24 hours: 30 or more is a disturbed day", warn: s.a >= 30 });
  }
  if (s.k != null) {
    parts.push({ label: "K", value: s.k.toFixed(1).replace(/\.0$/, ""), title: "Planetary K index, last 3 hours: 5 or more is a geomagnetic storm", warn: s.k >= 5 });
  }
  if (s.xray) {
    const flare = /^[MX]/.test(s.xray);
    parts.push({ label: "X-ray", value: s.xray, title: "GOES X-ray flux: M and X flares black out HF on the daylit side", warn: flare });
  }
  return parts;
}

/** A plain-text form of the sun indices, such as `SFI 127 · SSN 96 · A 13 · K 3.3 · X-ray B5.5`. */
export function sunLine(s: SolarIndices | null | undefined): string {
  return sunParts(s).map((p) => `${p.label} ${p.value}`).join(" · ");
}

/** A place on the heat layer: the stations reported there on one band, merged. */
export interface HeatCell {
  band: string;
  lat: number;
  lon: number;
  /** 0 to 1. Reports add up like chances: two at 0.5 make 0.75, never more than 1. */
  weight: number;
  /** Reports merged into the cell, and the best signal among them (dB). */
  count: number;
  best: number | null;
}

/** A link between two stations that heard each other. */
export interface HeatLink {
  band: string;
  a: { lat: number; lon: number };
  b: { lat: number; lon: number };
  /** 0 to 1: how bold to draw it. */
  weight: number;
  /** The two were in QSO, not just one hearing the other. */
  qso: boolean;
}

export interface Heat {
  cells: HeatCell[];
  links: HeatLink[];
}

/** The fields of a reported path the heat layer uses (a `PropPath`). */
export interface HeatPath {
  band: string;
  tx: { lat: number; lon: number };
  rx: { lat: number; lon: number };
  snr?: number | null;
  age: number;
  qso?: boolean;
}

/** Merges points into cells of a tenth of a degree, band by band. */
class Cells {
  #map = new Map<string, HeatCell>();

  add(band: string, lat: number, lon: number, weight: number, best: number | null, count = 1): void {
    if (!Number.isFinite(lat) || !Number.isFinite(lon) || weight <= 0) return;
    const key = `${band}|${Math.round(lat * 10)}|${Math.round(lon * 10)}`;
    const cell = this.#map.get(key);
    if (!cell) {
      this.#map.set(key, { band, lat, lon, weight: Math.min(1, weight), count, best });
      return;
    }
    cell.weight = 1 - (1 - cell.weight) * (1 - Math.min(1, weight));
    cell.count += count;
    if (best !== null && (cell.best === null || best > cell.best)) cell.best = best;
  }

  list(): HeatCell[] {
    return [...this.#map.values()];
  }
}

/** The heat layer for reported paths: heat at both ends of each, and a link between the
 *  two for reports from the last few minutes (and for QSOs anywhere in the window). Links
 *  are capped at `maxLinks`, freshest first. */
export function pathHeat(paths: readonly HeatPath[], windowMinutes: number, maxLinks = 1500): Heat {
  const cells = new Cells();
  const links: HeatLink[] = [];
  const sorted = [...paths].sort((p, q) => p.age - q.age);
  for (const p of sorted) {
    const w = pathIntensity(p.snr, p.age, windowMinutes);
    const best = p.snr ?? null;
    cells.add(p.band, p.tx.lat, p.tx.lon, w, best);
    cells.add(p.band, p.rx.lat, p.rx.lon, w, best);
    if (links.length < maxLinks && (p.age <= LINK_SECONDS || p.qso)) {
      const fresh = ageWeight(p.age, p.age <= LINK_SECONDS ? LINK_SECONDS / 60 : windowMinutes);
      links.push({
        band: p.band,
        a: p.tx,
        b: p.rx,
        weight: Math.max(0.15, snrWeight(p.snr) * (0.35 + 0.65 * fresh)),
        qso: !!p.qso,
      });
    }
  }
  return { cells: cells.list(), links };
}

/** The fields of a season point the heat layer uses (a `SeasonPoint`). */
export interface HeatSeasonPoint {
  band: string;
  lat: number;
  lon: number;
  qsos: number;
  years: number;
}

/** The heat layer for what the log worked at this hour and season: heat where the QSOs were,
 *  with a faint link from the station to each when there are few enough to read. */
export function seasonHeat(points: readonly HeatSeasonPoint[], home: { lat: number; lon: number } | null, maxLinks = 400): Heat {
  const cells = new Cells();
  for (const p of points) cells.add(p.band, p.lat, p.lon, seasonIntensity(p.qsos, p.years), null, p.qsos);
  const links: HeatLink[] =
    home && points.length <= maxLinks
      ? points.map((p) => ({ band: p.band, a: home, b: { lat: p.lat, lon: p.lon }, weight: 0.25 * seasonIntensity(p.qsos, p.years), qso: false }))
      : [];
  return { cells: cells.list(), links };
}

/** What the heat cells near a place say, band by band (long to short): the most reports and
 *  the best signal. */
export function heatAt(cells: readonly HeatCell[]): { band: string; count: number; best: number | null }[] {
  const by = new Map<string, { band: string; count: number; best: number | null }>();
  for (const c of cells) {
    const b = by.get(c.band) ?? { band: c.band, count: 0, best: null };
    b.count += c.count;
    if (c.best !== null && (b.best === null || c.best > b.best)) b.best = c.best;
    by.set(c.band, b);
  }
  const order = (band: string) => {
    const i = PROP_BANDS.indexOf(band);
    return i < 0 ? PROP_BANDS.length : i;
  };
  return [...by.values()].sort((a, b) => order(a.band) - order(b.band));
}
