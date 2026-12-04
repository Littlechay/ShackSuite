/** Modes offered in the entry form (ADIF mode names). */
export const COMMON_MODES: readonly string[] = [
  "SSB", "CW", "FM", "AM", "RTTY", "FT8", "FT4", "FT2", "JT65", "JT9", "MSK144", "Q65", "MFSK", "PSK",
  "DIGITALVOICE", "SSTV",
];

const DIGITAL_REPORT_MODES = new Set(["FT8", "FT4", "FT2", "JT65", "JT9", "MSK144", "Q65"]);

/** The usual signal report to start from for a mode. */
export function defaultRst(mode: string): string {
  const m = mode.trim().toUpperCase();
  if (m === "CW" || m === "RTTY" || m === "PSK" || m === "MFSK") return "599";
  if (DIGITAL_REPORT_MODES.has(m)) return "-10";
  return "59";
}

/** Accepts `1234`, `12:34`, `123456` or `12:34:56` and returns `HH:MM[:SS]`, or `null`. */
export function normaliseTime(input: string): string | null {
  const s = input.trim();
  if (/^\d{2}:\d{2}(:\d{2})?$/.test(s)) return s;
  if (/^\d{4}$/.test(s)) return `${s.slice(0, 2)}:${s.slice(2)}`;
  if (/^\d{6}$/.test(s)) return `${s.slice(0, 2)}:${s.slice(2, 4)}:${s.slice(4)}`;
  return null;
}

/** Accepts `2026-01-31` or `20260131` and returns `YYYY-MM-DD`, or `null`. */
export function normaliseDate(input: string): string | null {
  const s = input.trim();
  if (/^\d{4}-\d{2}-\d{2}$/.test(s)) return s;
  if (/^\d{8}$/.test(s)) return `${s.slice(0, 4)}-${s.slice(4, 6)}-${s.slice(6)}`;
  return null;
}

/** The current UTC date as `YYYY-MM-DD`. */
export function utcDate(now: Date = new Date()): string {
  return now.toISOString().slice(0, 10);
}

/** The current UTC time as `HH:MM:SS`. */
export function utcTime(now: Date = new Date()): string {
  return now.toISOString().slice(11, 19);
}
