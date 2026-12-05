import type { WsjtxDecode, WsjtxLink } from "./api";
import { bandForFreq } from "./bands";
import type { EntryPrefill } from "./spots";
import { activityPasses, decodeActivity, needPasses, tierFromStatus, type ActivityFilter, type NeedFilter } from "./needs";

/** A dial frequency in MHz as the entry form shows it: `14.074`, `14.0745`. */
export function formatDial(hz: number): string {
  const text = (hz / 1e6).toFixed(6).replace(/0+$/, "");
  const [whole, fraction = ""] = text.split(".");
  return `${whole}.${fraction.padEnd(3, "0")}`;
}

/** The four-character grid a CQ message ends with, if it has one. */
function gridOf(message: string): string | undefined {
  const last = message.trim().split(/\s+/).at(-1) ?? "";
  return /^[A-R]{2}[0-9]{2}$/i.test(last) ? last.toUpperCase() : undefined;
}

/** Entry-form values for logging the station calling CQ in a decode, or `null` for a
 *  decode that isn't a CQ. The frequency and mode come from WSJT-X's latest status. */
export function decodeToEntry(decode: WsjtxDecode, link: WsjtxLink | null): EntryPrefill | null {
  if (!decode.cq_call) return null;
  const status = link?.status;
  const entry: EntryPrefill = { callsign: decode.cq_call, freq: "" };
  const grid = gridOf(decode.message);
  if (grid) entry.grid = grid;
  if (status && status.dial_freq_hz > 0) {
    entry.freq = formatDial(status.dial_freq_hz);
    const band = bandForFreq(status.dial_freq_hz / 1e6);
    if (band) entry.band = band;
    if (status.mode) entry.mode = status.mode;
  }
  return entry;
}

/** Whether to show a decode, by what its sender would add and what it is doing: the same
 *  test the station cards use, so the table and the cards always agree. A decode with no
 *  recognisable sender shows only when nothing is filtered. */
export function decodePasses(decode: WsjtxDecode, need: NeedFilter, activity: ActivityFilter = "any"): boolean {
  if (need === "all" && activity === "any") return true;
  if (!decode.heard?.call) return false;
  const status = decode.heard.status ?? decode.status;
  return needPasses(decodeTier(decode), status, need) && activityPasses(decodeActivity(decode), activity);
}

/** The tier of the station sending a decode (for a CQ, the caller). */
export function decodeTier(decode: WsjtxDecode) {
  return decode.heard?.tier ?? tierFromStatus(decode.heard?.status ?? decode.status);
}
