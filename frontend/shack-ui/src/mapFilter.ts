// The map's filter: which band and mode the things plotted on it must be on, set by hand or
// taken from the radio. Shading and propagation can follow it too.

import { bandForFreq } from "./bands";

/** A band (empty for every band) and a mode (empty for every mode). The mode is a group
 *  (`cw`, `phone`, `digital`) or a mode as logged (`FT8`). */
export interface BandMode {
  band: string;
  mode: string;
}

/** The mode groups, as the server counts them for awards (`ModeGroup::of`). */
export type ModeGroup = "cw" | "phone" | "digital";

const GROUPS: readonly string[] = ["cw", "phone", "digital"];

/** The group a mode is in: CW, phone, or anything else counts as digital. */
export function modeGroup(mode: string): ModeGroup {
  const m = mode.trim().toUpperCase();
  if (m === "CW" || m === "CWR") return "cw";
  if (["SSB", "USB", "LSB", "AM", "FM"].includes(m)) return "phone";
  return "digital";
}

/** ADIF logs FT4 (and a few others) as `MFSK` with a submode, so a mode can have more than
 *  one name in the log and in reports. */
const SAME_MODE: Record<string, readonly string[]> = {
  FT4: ["FT4", "MFSK"],
  SSB: ["SSB", "USB", "LSB"],
};

/** Whether something in `mode` passes a mode filter. An unknown mode only passes "every mode". */
export function modeMatches(filter: string, mode: string | null | undefined): boolean {
  if (!filter) return true;
  if (!mode || !mode.trim()) return false;
  if (GROUPS.includes(filter)) return modeGroup(mode) === filter;
  const f = filter.toUpperCase();
  const m = mode.trim().toUpperCase();
  return (SAME_MODE[f] ?? [f]).includes(m);
}

/** Whether something on `band` passes a band filter. An unknown band only passes "every band". */
export function bandMatches(filter: string, band: string | null | undefined): boolean {
  return !filter || (!!band && band.toLowerCase() === filter.toLowerCase());
}

/** Whether something on this band and mode passes the filter. */
export function passesFilter(
  filter: BandMode,
  band: string | null | undefined,
  mode: string | null | undefined,
): boolean {
  return bandMatches(filter.band, band) && modeMatches(filter.mode, mode);
}

/** The modes, as logged, to ask the server's log for: it matches modes exactly, so a group
 *  is spelt out. Empty means every mode. The digital list is the common ones; a rare mode
 *  only shows with "All modes" or chosen by name. */
export function logModes(filter: string): string[] {
  switch (filter) {
    case "":
      return [];
    case "cw":
      return ["CW"];
    case "phone":
      return ["SSB", "AM", "FM"];
    case "digital":
      return [
        "FT8", "MFSK", "RTTY", "PSK", "PSK31", "JT65", "JT9", "JS8", "OLIVIA", "CONTESTI",
        "FSK441", "MSK144", "Q65", "FST4", "FST4W", "WSPR", "HELL", "SSTV", "PKT", "DIGITALVOICE",
      ];
    default:
      return [...(SAME_MODE[filter.toUpperCase()] ?? [filter.toUpperCase()])];
  }
}

/** What the radio is doing, from the rig link or, without one, from WSJT-X. */
export interface RadioNow {
  band: string | null;
  mode: string | null;
  /** Where it was read. */
  from: "radio" | "wsjtx";
}

interface RigLike {
  link: string;
  band?: string | null;
  freq_hz?: number | null;
  rig_mode?: string | null;
}
interface WsjtxLike {
  connected: boolean;
  status?: { dial_freq_hz: number; mode: string } | null;
}

/**
 * The band and mode the radio is on, as the map's filter would choose them: a voice mode is
 * "phone", CW is "cw", and a data mode is the mode WSJT-X is in when it is running, else
 * "digital". `null` when neither the radio nor WSJT-X says.
 */
export function radioBandMode(
  rig: RigLike | null | undefined,
  wsjtx: WsjtxLike | null | undefined,
  modes: readonly string[] = [],
): RadioNow | null {
  const ws = wsjtx?.connected ? (wsjtx.status ?? null) : null;
  const wsMode = ws?.mode?.trim().toUpperCase() || null;
  /** A WSJT-X mode the filter offers, else "digital". */
  const dataMode = () => (wsMode && modes.includes(wsMode) ? wsMode : "digital");
  if (rig?.link === "connected" && (rig.band || rig.freq_hz)) {
    const band = rig.band || (rig.freq_hz ? bandForFreq(rig.freq_hz / 1e6) : null);
    const m = rig.rig_mode?.trim().toUpperCase() ?? "";
    let mode: string | null;
    if (!m) mode = null;
    else if (m === "CW" || m === "CWR") mode = "cw";
    else if (["USB", "LSB", "AM", "FM", "WFM", "AMS", "SAM"].includes(m)) mode = "phone";
    else if (m === "RTTY" || m === "RTTYR") mode = modes.includes("RTTY") ? "RTTY" : "digital";
    else mode = dataMode();
    return { band, mode, from: "radio" };
  }
  if (ws && ws.dial_freq_hz > 0) {
    return { band: bandForFreq(ws.dial_freq_hz / 1e6), mode: wsMode ? dataMode() : null, from: "wsjtx" };
  }
  return null;
}

/** The kind of signal the forecast should allow for in a mode: CW, SSB, or FT8 for data. */
export function signalForMode(mode: string): "cw" | "ssb" | "ft8" | null {
  if (!mode) return null;
  const group = GROUPS.includes(mode) ? (mode as ModeGroup) : modeGroup(mode);
  return group === "cw" ? "cw" : group === "phone" ? "ssb" : "ft8";
}

/**
 * When a WSJT-X decode's period started, in milliseconds: its `HH:MM:SS` (UTC) on the day
 * closest to `now` (yesterday's when the clock time is ahead of now, as just after midnight).
 * `null` for a time that doesn't read.
 */
export function decodeTimeMs(time: string, now: number = Date.now()): number | null {
  const m = /^(\d{1,2}):?(\d{2}):?(\d{2})/.exec(time.trim());
  if (!m) return null;
  const [h, min, sec] = [Number(m[1]), Number(m[2]), Number(m[3])];
  if (h > 23 || min > 59 || sec > 59) return null;
  const d = new Date(now);
  let at = Date.UTC(d.getUTCFullYear(), d.getUTCMonth(), d.getUTCDate(), h, min, sec);
  // A minute's grace for a clock a little ahead of this computer's.
  if (at > now + 60_000) at -= 86_400_000;
  return at;
}
