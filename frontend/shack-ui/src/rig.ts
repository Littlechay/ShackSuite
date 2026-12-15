// The radio, for display: frequencies as a radio shows them, S units, and what a rig mode
// means for the log. The same rules as shackcore::rig on the server. Also the radio's other
// controls (split, RIT, preamp…), which the server describes in the rig state's `features`.

import type { RigControlGroup, RigFeatures, RigFuncFeature, RigLevelFeature, RigSetting } from "./api";
import { stationBands } from "./bands";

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

/** What the meter shows: signal strength when receiving; when transmitting, power, SWR and
 *  ALC where the radio reports them, and always how long this transmission has lasted. */
export interface RigMeter {
  tx: boolean;
  /** How full the bar is, 0 to 1. */
  fraction: number;
  label: string;
  title: string;
  /** The bar has a reading (otherwise it is an empty place holder). */
  reading: boolean;
}

/** `0:12`, `1:05` */
export function minutesSeconds(seconds: number): string {
  const s = Math.max(0, Math.floor(seconds));
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
}

/** The meter for a radio's state. `txSeconds` is how long the radio has been transmitting.
 *  When transmitting and the radio reports no power, the bar shows the transmission against
 *  the server's time limit instead. */
export function rigMeter(
  rig: {
    ptt: boolean;
    strength_db?: number | null;
    power?: number | null;
    power_w?: number | null;
    swr?: number | null;
    alc?: number | null;
    tx_timeout_s: number;
  },
  txSeconds = 0,
): RigMeter {
  if (rig.ptt) {
    const parts = [`TX ${minutesSeconds(txSeconds)}`];
    let fraction: number | null = null;
    let title = "Transmitting";
    if (rig.power != null) {
      parts.push(`PO ${Math.round(rig.power * 100)}%`);
      fraction = rig.power;
      title = "Output power, as a share of full power";
    } else if (rig.power_w != null) {
      parts.push(`PO ${Math.round(rig.power_w)} W`);
      fraction = Math.min(1, rig.power_w / 100);
      title = "Output power in watts (the bar is out of 100 W)";
    }
    if (rig.swr != null) parts.push(`SWR ${rig.swr.toFixed(1)}`);
    if (rig.alc != null) parts.push(`ALC ${Math.round(rig.alc * 100)}%`);
    if (fraction === null) {
      fraction = Math.min(1, txSeconds / Math.max(1, rig.tx_timeout_s));
      title = `Transmitting: the bar is this transmission against the ${minutesSeconds(rig.tx_timeout_s)} limit (the radio reports no power reading)`;
    }
    return { tx: true, fraction, label: parts.join(" · "), title, reading: true };
  }
  if (rig.strength_db == null) {
    return { tx: false, fraction: 0, label: "S —", title: "The radio doesn't report signal strength", reading: false };
  }
  return {
    tx: false,
    fraction: meterFraction(rig.strength_db),
    label: sUnits(rig.strength_db),
    title: `Signal strength: ${rig.strength_db} dB from S9`,
    reading: true,
  };
}

/** The usual dial frequencies (kHz) for FT8 and FT4, by band. */
const WSJT_DIALS: Record<string, Record<string, number>> = {
  FT8: {
    "160m": 1840, "80m": 3573, "60m": 5357, "40m": 7074, "30m": 10136, "20m": 14074, "17m": 18100,
    "15m": 21074, "12m": 24915, "10m": 28074, "6m": 50313, "2m": 144174,
  },
  FT4: {
    "80m": 3575.5, "40m": 7047.5, "30m": 10140, "20m": 14080, "17m": 18104, "15m": 21140, "12m": 24919,
    "10m": 28180, "6m": 50318, "2m": 144170,
  },
};

/** Where to put the radio and WSJT-X to work a station spotted at `freqKhz` in FT8 or FT4: the
 *  usual dial frequency (Hz) and the station's audio offset (Hz) above it. `null` when the
 *  spot isn't within an ordinary passband (0.1 to 3 kHz) above the usual dial frequency. */
export function wsjtDial(freqKhz: number, mode: string): { dialHz: number; rxDf: number } | null {
  const dials = WSJT_DIALS[mode.trim().toUpperCase()];
  if (!dials) return null;
  for (const dial of Object.values(dials)) {
    const offset = Math.round((freqKhz - dial) * 1000);
    if (offset >= 100 && offset <= 3000) return { dialHz: Math.round(dial * 1000), rxDf: offset };
  }
  return null;
}

// ------------------------------------------------------------------------------------------
// The radio's other controls

/** A control's last known setting, from a rig state's `controls`. `read` is false when the
 *  radio can't report it, so the value is what the Shack Suite last set. */
export function rigSetting(
  rig: { controls?: Record<string, RigSetting> | null } | null | undefined,
  id: string,
): RigSetting | null {
  return rig?.controls?.[id] ?? null;
}

/** Whether an on/off control is on, or null if not known. */
export function rigOn(rig: { controls?: Record<string, RigSetting> | null } | null | undefined, id: string): boolean | null {
  const v = rigSetting(rig, id)?.value;
  return v == null ? null : v !== 0;
}

/** An offset as shown: `+120 Hz`, `−1.25 kHz`, `0 Hz`. */
export function formatOffset(hz: number): string {
  const sign = hz > 0 ? "+" : hz < 0 ? "−" : "";
  const a = Math.abs(Math.round(hz));
  if (a >= 1000) return `${sign}${(a / 1000).toFixed(2).replace(/0$/, "")} kHz`;
  return `${sign}${a} Hz`;
}

/** A level's value in words: `50%`, `50% · 8 W`, `14 dB`, `Fast`. */
export function levelText(level: RigLevelFeature, value: number | null | undefined): string {
  if (value == null) return "—";
  if (level.choices.length > 0) {
    return level.choices.find((c) => c.value === value)?.label ?? String(value);
  }
  if (level.percent) {
    const pct = `${Math.round(value * 100)}%`;
    return level.full_scale_w ? `${pct} · ${Math.round(value * level.full_scale_w)} W` : pct;
  }
  return String(Math.round(value * 100) / 100);
}

/** The functions and levels in one group of the panel, in the server's order. */
export function controlsInGroup(
  features: RigFeatures | null | undefined,
  group: RigControlGroup,
): { funcs: RigFuncFeature[]; levels: RigLevelFeature[] } {
  return {
    funcs: (features?.funcs ?? []).filter((f) => f.group === group),
    levels: (features?.levels ?? []).filter((l) => l.group === group),
  };
}

/** Split offsets offered, in hertz above the receive frequency. */
export const SPLIT_OFFSETS: readonly number[] = [1000, 2000, 5000, 10000];

/** RIT and XIT steps offered, in hertz. */
export const OFFSET_STEPS: readonly number[] = [-100, -10, 10, 100];

/** The modes to offer: the radio's own where it lists them (in [`RIG_MODES`]' order), and the
 *  current mode whatever it is. */
export function rigModeChoices(
  radioModes: readonly string[] | null | undefined,
  current?: string | null,
): { mode: string; label: string }[] {
  const has = radioModes && radioModes.length > 0 ? new Set(radioModes) : null;
  const list = RIG_MODES.filter((m) => !has || has.has(m.mode));
  if (current && !list.some((m) => m.mode === current)) list.unshift({ mode: current, label: current });
  return list;
}

/** The bands to offer for band switching: those the radio transmits on, narrowed to the
 *  station's own bands where they are chosen, keeping the band the radio is on. */
export function rigBands(
  features: RigFeatures | null | undefined,
  stationChosen: readonly string[] | null | undefined,
  current?: string | null,
): string[] {
  return stationBands(stationChosen, features?.bands ?? [], current);
}

/** A DCS code as radios show it: `023`. */
export function dcsLabel(code: number): string {
  return String(code).padStart(3, "0");
}
