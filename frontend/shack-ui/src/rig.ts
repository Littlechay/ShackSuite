// The radio, for display: frequencies as a radio shows them, S units, and what a rig mode
// means for the log. The same rules as shackcore::rig on the server.

/** Hertz as a radio shows them: `14.074.00` (MHz, kHz, tens of hertz). */
export function formatFreq(hz: number): string {
  const mhz = Math.floor(hz / 1_000_000);
  const khz = Math.floor(hz / 1000) % 1000;
  const tens = Math.floor((hz % 1000) / 10);
  return `${mhz}.${String(khz).padStart(3, "0")}.${String(tens).padStart(2, "0")}`;
}

/**
 * A frequency as typed: `14.074` (MHz, with a point), `14074` or `14074.5` (kHz),
 * `14.074.00` (as a radio shows it), with or without `MHz`/`kHz`. Null if unreadable or
 * outside 30 kHz to 10 GHz.
 */
export function parseFreq(text: string): number | null {
  const t = text.trim().toLowerCase().replace(/[\s,]/g, "");
  let number = t;
  let unit: number;
  if (t.endsWith("mhz")) [number, unit] = [t.slice(0, -3), 1e6];
  else if (t.endsWith("khz")) [number, unit] = [t.slice(0, -3), 1e3];
  else if (t.endsWith("hz")) [number, unit] = [t.slice(0, -2), 1];
  else if ((t.match(/\./g) ?? []).length === 2) {
    const [mhz, khz, rest] = t.split(".");
    [number, unit] = [`${mhz}.${khz}${rest}`, 1e6];
  } else {
    const value = Number(t);
    if (t === "" || !Number.isFinite(value)) return null;
    unit = value < 1000 ? 1e6 : 1e3;
  }
  if (number === "" || !/^\d*\.?\d*$/.test(number)) return null;
  const hz = Math.round(Number(number) * unit);
  return Number.isFinite(hz) && hz >= 30_000 && hz <= 10e9 ? hz : null;
}

/** dB relative to S9 as S units: `S7`, `S9`, `S9+20`. */
export function sUnits(db: number): string {
  if (db > 0) return `S9+${db}`;
  const s = 9 + Math.floor(db / 6) + (((db % 6) + 6) % 6 >= 3 ? 1 : 0);
  return `S${Math.min(9, Math.max(0, s))}`;
}

/** What a rig mode means for the log, or null for a data mode the radio can't name. */
export function logModeFor(rigMode: string | null | undefined): { mode: string; submode: string | null } | null {
  switch ((rigMode ?? "").trim().toUpperCase()) {
    case "USB":
      return { mode: "SSB", submode: "USB" };
    case "LSB":
      return { mode: "SSB", submode: "LSB" };
    case "CW":
    case "CWR":
      return { mode: "CW", submode: null };
    case "AM":
    case "SAM":
    case "AMS":
      return { mode: "AM", submode: null };
    case "FM":
    case "FMN":
    case "WFM":
      return { mode: "FM", submode: null };
    default:
      return null;
  }
}

/** The rig modes offered for choosing (Hamlib's names), with what each is. */
export const RIG_MODES: readonly { mode: string; label: string }[] = [
  { mode: "USB", label: "USB" },
  { mode: "LSB", label: "LSB" },
  { mode: "CW", label: "CW" },
  { mode: "CWR", label: "CW reverse" },
  { mode: "AM", label: "AM" },
  { mode: "FM", label: "FM" },
  { mode: "RTTY", label: "RTTY (FSK)" },
  { mode: "PKTUSB", label: "Data USB" },
  { mode: "PKTLSB", label: "Data LSB" },
  { mode: "PKTFM", label: "Data FM" },
];

/** How far along an S-meter a strength is, 0 to 1: S0 to S9 fills 60%, S9 to S9+60 the rest. */
export function meterFraction(db: number): number {
  const f = db <= 0 ? 0.6 * Math.max(0, (db + 54) / 54) : 0.6 + 0.4 * Math.min(1, db / 60);
  return Math.round(f * 1000) / 1000;
}
