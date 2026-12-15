// Helpers for the propagation forecasts and readings shown on the map: looking a place up in
// a world grid (MUF, absorption, coverage), contour lines through a grid, setting the
// forecast against what stations are actually hearing, and the path forecast's greyline
// windows.

import type { GreylineWindow, Grid, PathKind, PropPath } from "./api";

/** The value in the cell containing a place, or null outside the grid. */
export function gridAt(grid: Grid, lat: number, lon: number): number | null {
  const r = Math.round((lat - grid.lat0) / grid.dlat);
  if (r < 0 || r >= grid.rows) return null;
  const span = grid.cols * grid.dlon;
  const c = Math.round((((lon - grid.lon0) % span) + span) % span / grid.dlon) % grid.cols;
  return grid.values[r * grid.cols + c] ?? null;
}

/** A contour line's pieces at one level, as [lon, lat] pairs: each piece a straight segment
 *  through one cell. Longitudes may run past 180 where a line crosses the date line; the
 *  map's projection wraps them. */
export interface Contour {
  level: number;
  segments: [[number, number], [number, number]][];
}

/** Contour lines through a grid at the given levels, by marching squares. The grid is taken
 *  as wrapping round in longitude. Segments are straight within a cell, which at 2° by 4°
 *  is smooth enough for a world map. */
export function contours(grid: Grid, levels: readonly number[]): Contour[] {
  const { rows, cols, lat0, lon0, dlat, dlon, values } = grid;
  const v = (r: number, c: number) => values[r * cols + (c % cols)] ?? 0;
  return levels.map((level) => {
    const segments: Contour["segments"] = [];
    for (let r = 0; r + 1 < rows; r++) {
      for (let c = 0; c < cols; c++) {
        // Corners: a south-west, b south-east, c2 north-east, d north-west.
        const a = v(r, c), b = v(r, c + 1), c2 = v(r + 1, c + 1), d = v(r + 1, c);
        const x0 = lon0 + c * dlon, y0 = lat0 + r * dlat;
        const t = (p: number, q: number) => (level - p) / (q - p);
        const south: [number, number] = [x0 + t(a, b) * dlon, y0];
        const east: [number, number] = [x0 + dlon, y0 + t(b, c2) * dlat];
        const north: [number, number] = [x0 + t(d, c2) * dlon, y0 + dlat];
        const west: [number, number] = [x0, y0 + t(a, d) * dlat];
        const code = (a >= level ? 1 : 0) | (b >= level ? 2 : 0) | (c2 >= level ? 4 : 0) | (d >= level ? 8 : 0);
        switch (code) {
          case 0: case 15: break;
          case 1: case 14: segments.push([west, south]); break;
          case 2: case 13: segments.push([south, east]); break;
          case 3: case 12: segments.push([west, east]); break;
          case 4: case 11: segments.push([east, north]); break;
          case 6: case 9: segments.push([south, north]); break;
          case 7: case 8: segments.push([west, north]); break;
          // Saddles: decide by the middle of the cell.
          case 5: case 10: {
            const centre = (a + b + c2 + d) / 4 >= level;
            if ((code === 5) === centre) {
              segments.push([west, north], [south, east]);
            } else {
              segments.push([west, south], [east, north]);
            }
            break;
          }
        }
      }
    }
    return { level, segments };
  });
}

/** Where the MUF map draws its lines: the bottom of each band from 40 m up, so a line says
 *  "inside here, this band is below the MUF for a 3000 km hop". */
export const MUF_LEVELS: readonly { mhz: number; band: string }[] = [
  { mhz: 7, band: "40m" },
  { mhz: 10.1, band: "30m" },
  { mhz: 14, band: "20m" },
  { mhz: 18.068, band: "17m" },
  { mhz: 21, band: "15m" },
  { mhz: 24.89, band: "12m" },
  { mhz: 28, band: "10m" },
];

/** How strongly a cell of a field is drawn (0 to 1), from its value: absorption from 1 to
 *  20 MHz, coverage from 10 to 90 %, MUF from 5 to 35 MHz. Below the bottom nothing is
 *  drawn. Strength alone shows the amount, so it reads with any kind of colour vision. */
export function fieldStrength(kind: "absorption" | "coverage" | "muf", value: number): number {
  const [lo, hi] = kind === "absorption" ? [1, 20] : kind === "coverage" ? [10, 90] : [5, 35];
  if (!(value >= lo)) return 0;
  return Math.min(1, 0.15 + (0.85 * (value - lo)) / (hi - lo));
}

/** Bands the forecast covers, long to short (the server forecasts these; 2 m isn't). */
export const FORECAST_BANDS: readonly string[] = [
  "160m", "80m", "60m", "40m", "30m", "20m", "17m", "15m", "12m", "10m", "6m",
];

/** What a forecast says of a band beyond its chance. */
export interface BandSignal {
  snr?: number | null;
  snr_out?: number | null;
  snr_in?: number | null;
  path?: PathKind | null;
  beam?: number | null;
}

const signed = (db: number) => `${db > 0 ? "+" : ""}${db} dB`;

/** A band's signals and way round, for a tooltip: ", you there +4 dB, them here +16 dB; long
 *  path, beam 158°". Both signals are given when they differ; the way round when it isn't the
 *  short path. */
export function bandDetail(b: BandSignal): string {
  let out = "";
  if (b.snr_out != null && b.snr_in != null && b.snr_out !== b.snr_in) {
    out = `, you there ${signed(b.snr_out)}, them here ${signed(b.snr_in)}`;
  } else if (b.snr != null) {
    out = `, ${signed(b.snr)}`;
  }
  if (b.path === "long" || b.path === "skew") {
    out += `; ${b.path === "long" ? "long" : "skew"} path${b.beam != null ? `, beam ${b.beam}°` : ""}`;
  }
  return out;
}

/** A short tag for a band carried other than by the short path: "LP", "Skew". */
export function pathTag(b: BandSignal): string {
  return b.path === "long" ? "LP" : b.path === "skew" ? "Skew" : "";
}

/** The chance (%) a forecast gives, in words. */
export function chanceWords(pct: number): string {
  if (pct >= 90) return "very likely";
  if (pct >= 70) return "likely";
  if (pct >= 50) return "more often than not";
  if (pct >= 25) return "sometimes";
  if (pct >= 10) return "now and then";
  return "unlikely";
}

/** A live report set against the forecast: where the far station is, and what the forecast
 *  gave for reaching it. */
export interface ReportCheck {
  lat: number;
  lon: number;
  /** The far station. */
  call: string;
  /** The station near you in the report. */
  near: string;
  /** Whether the far station heard the near one (rather than the near one hearing it). */
  farHeard: boolean;
  /** The best signal report, dB, if there was one. */
  snr: number | null;
  /** Seconds since the newest report. */
  age: number;
  source: PropPath["source"];
  mode: string | null;
  /** The forecast chance (%) of reaching the far station's place. */
  predicted: number;
  /** Whether the forecast had the band open there (at least `threshold`). */
  agreed: boolean;
}

export interface Comparison {
  checks: ReportCheck[];
  /** How many of the reports landed where the forecast had the band open. */
  agreed: number;
  /** Their share, 0 to 1, or null with no reports. */
  share: number | null;
}

const toRad = Math.PI / 180;
function km(a: { lat: number; lon: number }, b: { lat: number; lon: number }): number {
  const dla = (b.lat - a.lat) * toRad;
  const dlo = (b.lon - a.lon) * toRad;
  const h = Math.sin(dla / 2) ** 2 + Math.cos(a.lat * toRad) * Math.cos(b.lat * toRad) * Math.sin(dlo / 2) ** 2;
  return 2 * 6371 * Math.asin(Math.min(1, Math.sqrt(h)));
}

/** Sets live reports against a coverage forecast from `home`: every report on the band
 *  with one end within `nearKm` of home stands for "a station near you was heard there"
 *  (or heard a station there). The far end is looked up in the forecast. Ends nearer home
 *  than `minKm` are left out: ground wave and NVIS say little about the forecast. */
export function compareWithReports(
  coverage: Grid,
  paths: readonly PropPath[],
  home: { lat: number; lon: number },
  band: string,
  { nearKm = 1000, minKm = 1500, threshold = 50 } = {},
): Comparison {
  const seen = new Set<string>();
  const checks: ReportCheck[] = [];
  for (const p of paths) {
    if (p.band !== band) continue;
    const txNear = km(home, p.tx) <= nearKm;
    const rxNear = km(home, p.rx) <= nearKm;
    if (txNear === rxNear) continue;
    const far = txNear ? p.rx : p.tx;
    if (km(home, far) < minKm) continue;
    // One mark per far square: the paths are grouped by square already, but each way round.
    const key = `${Math.round(far.lat)}/${Math.round(far.lon)}`;
    if (seen.has(key)) continue;
    seen.add(key);
    const predicted = gridAt(coverage, far.lat, far.lon) ?? 0;
    checks.push({
      lat: far.lat,
      lon: far.lon,
      call: far.call,
      near: txNear ? p.tx.call : p.rx.call,
      farHeard: txNear,
      snr: p.snr ?? null,
      age: p.age,
      source: p.source,
      mode: p.mode ?? null,
      predicted,
      agreed: predicted >= threshold,
    });
  }
  const agreed = checks.filter((c) => c.agreed).length;
  return { checks, agreed, share: checks.length ? agreed / checks.length : null };
}

/** The bands on which a path is known to be open now: a report links a station within
 *  `nearKm` of one end with a station within `nearKm` of the other, either way round. */
export function bandsHeardBetween(
  paths: readonly PropPath[],
  a: { lat: number; lon: number },
  b: { lat: number; lon: number },
  nearKm = 1000,
): Set<string> {
  const bands = new Set<string>();
  for (const p of paths) {
    const forward = km(p.tx, a) <= nearKm && km(p.rx, b) <= nearKm;
    const back = km(p.tx, b) <= nearKm && km(p.rx, a) <= nearKm;
    if (forward || back) bands.add(p.band);
  }
  return bands;
}

/** Ionosonde readings older than this (minutes) are not current: they are neither plotted nor
 *  used to correct the model (the server's limit is the same). */
export const IONOSONDE_MAX_AGE_MIN = 90;

/** The ionosondes with a current reading at `nowMs`. KC2G's list keeps a station's last
 *  reading however old, so a station that went off the air years ago is still in it. Times
 *  without a zone are UTC. */
export function currentIonosondes<T extends { time: string }>(
  stations: readonly T[],
  nowMs: number,
  maxAgeMin = IONOSONDE_MAX_AGE_MIN,
): T[] {
  return stations.filter((s) => {
    const t = Date.parse(/[zZ]|[+-]\d\d:?\d\d$/.test(s.time) ? s.time : `${s.time}Z`);
    // A few minutes ahead is clock difference; further ahead is a bad time.
    return Number.isFinite(t) && t >= nowMs - maxAgeMin * 60_000 && t <= nowMs + 10 * 60_000;
  });
}

/** Milliseconds from an ISO time; times without a zone are UTC. */
function isoMs(t: string): number {
  return Date.parse(/[zZ]|[+-]\d\d:?\d\d$/.test(t) ? t : `${t}Z`);
}

/** "16:37" from an ISO time, in UTC. */
export function utcHhmm(t: string): string {
  return new Date(isoMs(t)).toISOString().slice(11, 16);
}

/** A greyline window is worth showing when it raises the chance of a usable signal by at
 *  least this many points: on a band that is wide open anyway (or shut whatever happens) it
 *  makes no difference you could use. */
export const GREYLINE_MIN_RISE = 5;

/** Whether a window raises the chance enough to show. */
export function windowMatters(w: GreylineWindow): boolean {
  return w.reliability - w.reliability_without >= GREYLINE_MIN_RISE;
}

/** The windows worth showing that haven't closed by `nowMs`, soonest first. */
export function upcomingWindows(windows: readonly GreylineWindow[], nowMs: number): GreylineWindow[] {
  return windows
    .filter((w) => windowMatters(w) && isoMs(w.end) >= nowMs - 60_000)
    .sort((a, b) => isoMs(a.start) - isoMs(b.start));
}

/** Whether a greyline window is open at `nowMs`. */
export function windowOpen(w: GreylineWindow, nowMs: number): boolean {
  return isoMs(w.start) <= nowMs && nowMs <= isoMs(w.end) + 60_000;
}

/** Whose sunrise or sunset a window comes from: "your sunrise", "VK3DCL's sunset" (`there`
 *  names the far end; "their" when not given), noting a mutual greyline. */
export function windowCause(w: GreylineWindow, there = "their"): string {
  const whose = w.at === "from" ? "your" : there === "their" ? "their" : `${there}'s`;
  return `${whose} ${w.event}${w.both_ends ? ", both ends on the greyline" : ""}`;
}

/** A window in one line: "80m 16:37–17:07 UTC, your sunrise, +7.6 dB, 82% to 98%". */
export function windowText(w: GreylineWindow, there?: string): string {
  return `${w.band} ${utcHhmm(w.start)}–${utcHhmm(w.end)} UTC, ${windowCause(w, there)}, +${w.gain_db.toFixed(1)} dB, ${w.reliability_without}% to ${w.reliability}%`;
}

/** The UTC hours (0 to 23) of the day starting at `dayStartMs` that a window touches, for
 *  marking it on the day chart. */
export function windowHours(w: GreylineWindow, dayStartMs: number): number[] {
  const hour = 3_600_000;
  const first = Math.floor((isoMs(w.start) - dayStartMs) / hour);
  const last = Math.floor((isoMs(w.end) - dayStartMs) / hour);
  const out: number[] = [];
  for (let h = Math.max(0, first); h <= Math.min(23, last); h++) out.push(h);
  return out;
}
