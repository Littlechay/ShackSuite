/** Signal history of stations heard through WSJT-X: one SNR sample per decode, kept for as
 *  long as we keep hearing the station, for the sparkline on its station card. Network-free
 *  and framework-free, so the rules are tested on their own. */

/** One decode's signal report: when it was decoded (ms since the epoch) and its SNR in dB. */
export interface SnrSample {
  t: number;
  snr: number;
}

export interface SnrHistoryOptions {
  /** A station silent for longer than this has gone: the next decode starts a new run. */
  gapMs: number;
  /** Samples older than this before a station's latest one are let go. */
  keepMs: number;
  /** At most this many samples per station (the oldest go first). */
  maxSamples: number;
}

/** Fifteen minutes' silence ends a run; two hours of samples is plenty for a sparkline. */
export const SNR_HISTORY_DEFAULTS: SnrHistoryOptions = {
  gapMs: 15 * 60_000,
  keepMs: 2 * 3600_000,
  maxSamples: 500,
};

/** Milliseconds past midnight UTC of a decode's `HH:MM:SS` or `HH:MM:SS.s` time. */
function msOfDay(time: string): number {
  const [h, m, s] = time.split(":").map(Number);
  return Math.round(((h ?? 0) * 3600 + (m ?? 0) * 60 + (s ?? 0)) * 1000);
}

/** When a decode was made, as ms since the epoch: its UTC time of day on `now`'s UTC date,
 *  or the day before when that would be more than a minute in the future (just past
 *  midnight). The same decode always gives the same instant, whenever it is worked out. */
export function decodeInstant(time: string, now: Date): number {
  const day = Date.UTC(now.getUTCFullYear(), now.getUTCMonth(), now.getUTCDate());
  const t = day + msOfDay(time);
  return t > now.getTime() + 60_000 ? t - 86_400_000 : t;
}

/** Samples per callsign, in time order. A decode at an instant already held for that station
 *  is ignored, so the same decode arriving twice (loaded, then pushed) counts once. */
export class SnrHistory {
  readonly #byCall = new Map<string, SnrSample[]>();
  readonly #opts: SnrHistoryOptions;

  constructor(options: Partial<SnrHistoryOptions> = {}) {
    this.#opts = { ...SNR_HISTORY_DEFAULTS, ...options };
  }

  /** Adds a sample; true if anything changed. */
  add(call: string, t: number, snr: number): boolean {
    const key = call.toUpperCase();
    const list = this.#byCall.get(key) ?? [];
    // Usually the newest: append. Otherwise (loading a list of older decodes) insert in order.
    let i = list.length;
    while (i > 0 && list[i - 1]!.t > t) i--;
    if (i > 0 && list[i - 1]!.t === t) return false;
    list.splice(i, 0, { t, snr });
    this.#byCall.set(key, this.#trim(list));
    return true;
  }

  /** Keeps only the latest run (after the last long silence), within `keepMs` and `maxSamples`. */
  #trim(list: SnrSample[]): SnrSample[] {
    const { gapMs, keepMs, maxSamples } = this.#opts;
    let start = 0;
    for (let i = 1; i < list.length; i++) if (list[i]!.t - list[i - 1]!.t > gapMs) start = i;
    const last = list[list.length - 1]!.t;
    while (start < list.length - 1 && last - list[start]!.t > keepMs) start++;
    start = Math.max(start, list.length - maxSamples);
    return start > 0 ? list.slice(start) : list;
  }

  /** A station's samples, oldest first (empty if none). */
  get(call: string): readonly SnrSample[] {
    return this.#byCall.get(call.toUpperCase()) ?? [];
  }

  /** Forgets stations not heard for `gapMs` before `now`; true if any were forgotten. */
  prune(now: number): boolean {
    let changed = false;
    for (const [call, list] of this.#byCall) {
      if (now - list[list.length - 1]!.t > this.#opts.gapMs) {
        this.#byCall.delete(call);
        changed = true;
      }
    }
    return changed;
  }

  clear(): void {
    this.#byCall.clear();
  }

  get size(): number {
    return this.#byCall.size;
  }
}

/** A sparkline drawn in a `width` × `height` box: the SVG path of the line (a new segment
 *  after each silence longer than `breakMs`), where the latest sample is, and the dB range
 *  shown. Time runs left to right from the first sample to the latest; louder is higher.
 *  The range is at least `minSpanDb` (centred on the samples) so a steady signal stays flat
 *  rather than every 1 dB wobble filling the height. `null` with no samples. */
export function sparkline(
  samples: readonly SnrSample[],
  box: { width: number; height: number; pad?: number; minSpanDb?: number; breakMs?: number },
): { path: string; last: { x: number; y: number }; low: number; high: number } | null {
  if (samples.length === 0) return null;
  const pad = box.pad ?? 1.5;
  const minSpan = box.minSpanDb ?? 10;
  const breakMs = box.breakMs ?? Infinity;
  let low = Infinity;
  let high = -Infinity;
  for (const s of samples) {
    low = Math.min(low, s.snr);
    high = Math.max(high, s.snr);
  }
  if (high - low < minSpan) {
    const mid = (high + low) / 2;
    low = mid - minSpan / 2;
    high = mid + minSpan / 2;
  }
  const t0 = samples[0]!.t;
  const span = samples[samples.length - 1]!.t - t0;
  const w = box.width - 2 * pad;
  const h = box.height - 2 * pad;
  // A single sample (or all at one instant) sits at the right, beside the figure it explains.
  const x = (t: number) => (span > 0 ? pad + ((t - t0) / span) * w : box.width - pad);
  const y = (snr: number) => pad + (1 - (snr - low) / (high - low)) * h;
  const r = (n: number) => Math.round(n * 10) / 10;
  let path = "";
  samples.forEach((s, i) => {
    const moveTo = i === 0 || s.t - samples[i - 1]!.t > breakMs;
    path += `${moveTo ? (i ? " M" : "M") : " L"}${r(x(s.t))} ${r(y(s.snr))}`;
  });
  const end = samples[samples.length - 1]!;
  return { path, last: { x: r(x(end.t)), y: r(y(end.snr)) }, low, high };
}

export type SnrDirection = "rising" | "falling" | "steady";

/** Whether a signal is getting stronger: the mean of the latest few samples against the
 *  earliest few, 3 dB or more either way. `null` with fewer than four samples. */
export function snrDirection(samples: readonly SnrSample[]): SnrDirection | null {
  if (samples.length < 4) return null;
  const n = Math.min(4, Math.floor(samples.length / 2));
  const mean = (list: readonly SnrSample[]) => list.reduce((sum, s) => sum + s.snr, 0) / list.length;
  const change = mean(samples.slice(-n)) - mean(samples.slice(0, n));
  return change >= 3 ? "rising" : change <= -3 ? "falling" : "steady";
}

/** A sentence describing the history, for the tooltip and screen readers:
 *  "Heard for 12 min, 34 decodes, −21 to −6 dB, now −8 dB, rising". */
export function describeSnr(samples: readonly SnrSample[]): string {
  if (samples.length === 0) return "";
  const db = (n: number) => (n > 0 ? `+${n}` : n < 0 ? `−${-n}` : "0");
  const last = samples[samples.length - 1]!;
  if (samples.length === 1) return `Heard once so far, ${db(last.snr)} dB`;
  const minutes = Math.round((last.t - samples[0]!.t) / 60_000);
  const span = minutes < 1 ? "under a minute" : `${minutes} min`;
  let low = Infinity;
  let high = -Infinity;
  for (const s of samples) {
    low = Math.min(low, s.snr);
    high = Math.max(high, s.snr);
  }
  const range = low === high ? `steady at ${db(low)} dB` : `${db(low)} to ${db(high)} dB, now ${db(last.snr)} dB`;
  const direction = low === high ? null : snrDirection(samples);
  return `Heard for ${span}, ${samples.length} decodes, ${range}${direction ? `, ${direction}` : ""}`;
}
