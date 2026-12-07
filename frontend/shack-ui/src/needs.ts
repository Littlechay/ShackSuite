import type { Award, Heard, Need, Spot, SpotStatus, Tier, WsjtxDecode } from "./api";
import { distanceKm, type LatLon } from "./geo";
import { isSignOff, sameStation } from "./callers";

/** Tiers, most wanted first. */
export const TIERS: readonly Tier[] = [
  "dxcc",
  "dxcc_unconfirmed",
  "slot",
  "award",
  "new_call",
  "worked",
  "confirmed",
];

/** How each tier is named on screen. */
export const TIER_LABEL: Record<Tier, string> = {
  dxcc: "New country",
  dxcc_unconfirmed: "Unconfirmed country",
  slot: "New band or mode",
  award: "New for an award",
  new_call: "New call",
  worked: "Worked",
  confirmed: "Confirmed",
};

/** Tier names short enough for a card or a compact row. */
export const TIER_SHORT: Record<Tier, string> = {
  dxcc: "ATNO",
  dxcc_unconfirmed: "Unconfirmed",
  slot: "Band/mode",
  award: "Award",
  new_call: "New call",
  worked: "Worked",
  confirmed: "Confirmed",
};

/** Tiers worth stopping for: something new (or unconfirmed) for an award. */
export const NEEDED_TIERS: readonly Tier[] = ["dxcc", "dxcc_unconfirmed", "slot", "award"];

/** Tiers that concern the DXCC entity: new, unconfirmed, or new on this band or mode. */
export const COUNTRY_TIERS: readonly Tier[] = ["dxcc", "dxcc_unconfirmed", "slot"];

/** Which stations to show, by what they would add. The same choices on every list. */
export type NeedFilter = "all" | "needed" | "country" | "atno" | "unconfirmed";

/** Whether a station passes a need filter. `status` is its plain status, used only for
 *  "not yet confirmed". */
export function needPasses(tier: Tier, status: SpotStatus | null | undefined, show: NeedFilter): boolean {
  switch (show) {
    case "atno":
      return tier === "dxcc";
    case "country":
      return COUNTRY_TIERS.includes(tier);
    case "needed":
      return NEEDED_TIERS.includes(tier);
    case "unconfirmed":
      return status !== "confirmed" && tier !== "confirmed";
    default:
      return true;
  }
}

/** Position of a tier in [`TIERS`]: lower is more wanted. */
export function tierRank(tier: Tier): number {
  return TIERS.indexOf(tier);
}

/** The tier for a status from a server too old to send one. */
export function tierFromStatus(status: SpotStatus | null | undefined): Tier {
  switch (status) {
    case "atno":
      return "dxcc";
    case "new_band":
    case "new_mode":
      return "slot";
    case "worked":
      return "worked";
    case "confirmed":
      return "confirmed";
    default:
      return "new_call";
  }
}

/** The CSS class for a tier's colour: `tier-dxcc`, `tier-dxcc-unconfirmed` and so on. */
export function tierClass(tier: Tier): string {
  return `tier-${tier.replace(/_/g, "-")}`;
}

/** Award names as operators know them. */
export const AWARD_LABEL: Record<Award, string> = {
  dxcc: "DXCC",
  waz: "WAZ (CQ zones)",
  itu: "ITU zones",
  was: "WAS (US states)",
  grid: "Grid squares",
  wpx: "WPX (prefixes)",
  iota: "IOTA (islands)",
  sota: "SOTA (summits)",
  pota: "POTA (parks)",
};

/** A short tag for a need: `ATNO`, `Unconfirmed`, `New on 20m`, `CQ 25`, `PM74`. */
export function needTag(n: Need): string {
  switch (n.award) {
    case "dxcc":
      if (n.kind === "new") return "ATNO";
      if (n.kind === "unconfirmed") return "Unconfirmed";
      return `New on ${n.value}`;
    case "waz":
      return `WAZ ${n.value}`;
    case "itu":
      return `ITU ${n.value}`;
    case "was":
      return `WAS ${n.value}`;
    case "grid":
      return n.value;
    case "wpx":
      return `WPX ${n.value}`;
    case "iota":
      return `IOTA ${n.value}`;
    case "sota":
      return `SOTA ${n.value}`;
    case "pota":
      return `POTA ${n.value}`;
  }
}

/** A need spelled out, for a tooltip or a screen reader. */
export function needText(n: Need): string {
  switch (n.award) {
    case "dxcc":
      if (n.kind === "new") return `New DXCC entity: ${n.value}`;
      if (n.kind === "unconfirmed") return `${n.value} is worked but not confirmed`;
      if (n.kind === "new_band") return `Country new on ${n.value}`;
      return `Country new in ${n.value}`;
    case "waz":
      return `New CQ zone ${n.value}`;
    case "itu":
      return `New ITU zone ${n.value}`;
    case "was":
      return `New state ${n.value}`;
    case "grid":
      return `New grid square ${n.value}`;
    case "wpx":
      return `New prefix ${n.value}`;
    case "iota":
      return `New IOTA island ${n.value}`;
    case "sota":
      return `New SOTA summit ${n.value}`;
    case "pota":
      return `New POTA park ${n.value}`;
  }
}

/** What a heard station is doing, judged from its latest message. `called_you`: its latest
 *  message was to us, but it hasn't repeated it for a while, so it has stopped calling. */
export type Activity = "calling_you" | "called_you" | "cq" | "ending" | "busy";

export const ACTIVITY_LABEL: Record<Activity, string> = {
  calling_you: "Calling you",
  called_you: "Called you",
  cq: "Calling CQ",
  ending: "Signing off",
  busy: "In a QSO",
};

/** Whether a station doing this can be called now (it is free, or about to be). */
export function isCallable(a: Activity): boolean {
  return a !== "busy";
}

/** Which stations to show, by what they are doing. */
export type ActivityFilter = "any" | "free" | "cq";

/** Whether a station doing `a` passes an activity filter. */
export function activityPasses(a: Activity, show: ActivityFilter): boolean {
  if (show === "cq") return a === "cq";
  if (show === "free") return isCallable(a);
  return true;
}

/** What the station sending a decode is doing, judged from the message. */
export function decodeActivity(d: WsjtxDecode): Activity {
  return activityOf(d, d.heard?.call ?? "");
}

function activityOf(d: WsjtxDecode, call: string): Activity {
  // A sign-off ends a contact, even one with us: the station isn't calling.
  if (isSignOff(d.message)) return "ending";
  if (d.to_me) return "calling_you";
  if (d.cq_call === call) return "cq";
  return "busy";
}

/** A station heard in the decodes: its latest decode, summed up. */
export interface HeardStation {
  call: string;
  tier: Tier;
  needs: Need[];
  heard: Heard;
  /** The latest decode from it. */
  decode: WsjtxDecode;
  activity: Activity;
  snr: number;
  df: number;
  /** Seconds since its latest decode. */
  ageSeconds: number;
  /** How many decodes from it are in the list. */
  count: number;
  /** Kilometres from the station, when both ends are known. */
  distanceKm: number | null;
}

/** Seconds past midnight UTC of an `HH:MM:SS` time. */
function secondsOfDay(time: string): number {
  const [h, m, s] = time.split(":").map(Number);
  return (h ?? 0) * 3600 + (m ?? 0) * 60 + Math.floor(s ?? 0);
}

/** Seconds from a decode's `HH:MM:SS` (UTC) to `now`, allowing for midnight. */
export function decodeAge(time: string, now: Date): number {
  const nowSeconds = now.getUTCHours() * 3600 + now.getUTCMinutes() * 60 + now.getUTCSeconds();
  return (nowSeconds - secondsOfDay(time) + 86400) % 86400;
}

/** Groups decodes (newest first) into one entry per station heard, leaving out our own
 *  callsign and stations last heard more than `maxAgeSeconds` ago. */
export function stationsFromDecodes(
  decodes: readonly WsjtxDecode[],
  options: {
    now: Date;
    ownCall?: string;
    home?: LatLon | null;
    maxAgeSeconds?: number;
    /** A station whose latest message to us is older than this has stopped calling. */
    callingSeconds?: number;
    /** Stations just worked: their last messages to us are the contact ending, not a call. */
    finished?: readonly string[];
  },
): HeardStation[] {
  const own = (options.ownCall ?? "").toUpperCase();
  const maxAge = options.maxAgeSeconds ?? 120;
  const byCall = new Map<string, HeardStation>();
  for (const d of decodes) {
    const heard = d.heard;
    if (!heard?.call) continue;
    const call = heard.call;
    if (own && (call === own || call.split("/").includes(own))) continue;
    const seen = byCall.get(call);
    if (seen) {
      seen.count++;
      continue;
    }
    const ageSeconds = decodeAge(d.time, options.now);
    if (ageSeconds > maxAge) continue;
    const position = heard.position;
    let activity = activityOf(d, call);
    if (activity === "calling_you" && options.finished?.some((f) => sameStation(f, call))) activity = "ending";
    if (activity === "calling_you" && options.callingSeconds != null && ageSeconds > options.callingSeconds) {
      activity = "called_you";
    }
    byCall.set(call, {
      call,
      tier: heard.tier ?? tierFromStatus(heard.status),
      needs: heard.needs ?? [],
      heard,
      decode: d,
      activity,
      snr: d.snr,
      df: d.df,
      ageSeconds,
      count: 1,
      distanceKm: options.home && position ? distanceKm(options.home, position) : null,
    });
  }
  return [...byCall.values()];
}

/** A spotted station: its latest spot on a band. */
export interface SpottedStation {
  key: string;
  call: string;
  tier: Tier;
  needs: Need[];
  spot: Spot;
  /** How many spots of it on that band are in the list. */
  count: number;
  distanceKm: number | null;
}

/** Groups spots (newest first) into one entry per station and band. */
export function stationsFromSpots(spots: readonly Spot[], home?: LatLon | null): SpottedStation[] {
  const byKey = new Map<string, SpottedStation>();
  for (const s of spots) {
    const key = `${s.dx_call}|${s.band ?? s.freq_khz.toFixed(0)}`;
    const seen = byKey.get(key);
    if (seen) {
      seen.count++;
      continue;
    }
    byKey.set(key, {
      key,
      call: s.dx_call,
      tier: s.tier ?? tierFromStatus(s.status),
      needs: s.needs ?? [],
      spot: s,
      count: 1,
      distanceKm: home && s.position ? distanceKm(home, s.position) : null,
    });
  }
  return [...byKey.values()];
}

/** How a list of stations can be sorted. */
export type StationSort = "need" | "signal" | "distance" | "audio" | "frequency" | "recent";

/** What the sorts need to know about a station. */
export interface Sortable {
  call: string;
  tier: Tier;
  needs: readonly Need[];
  snr?: number | null;
  distanceKm: number | null;
  df?: number | null;
  freq?: number | null;
  ageSeconds?: number | null;
}

/** Compares two stations for a sort. Ties fall back to most wanted, then callsign, so the
 *  order is stable between updates. */
export function compareStations(by: StationSort, a: Sortable, b: Sortable): number {
  const need = () => tierRank(a.tier) - tierRank(b.tier) || b.needs.length - a.needs.length;
  const nullLast = (x: number | null | undefined, y: number | null | undefined, desc: boolean) => {
    if (x == null && y == null) return 0;
    if (x == null) return 1;
    if (y == null) return -1;
    return desc ? y - x : x - y;
  };
  let order = 0;
  switch (by) {
    case "need":
      order = need() || nullLast(a.snr, b.snr, true);
      break;
    case "signal":
      order = nullLast(a.snr, b.snr, true);
      break;
    case "distance":
      order = nullLast(a.distanceKm, b.distanceKm, true);
      break;
    case "audio":
      order = nullLast(a.df, b.df, false);
      break;
    case "frequency":
      order = nullLast(a.freq, b.freq, false);
      break;
    case "recent":
      order = nullLast(a.ageSeconds, b.ageSeconds, false);
      break;
  }
  return order || need() || a.call.localeCompare(b.call);
}

/** Puts items in the order of `previous` (a list of keys), with items not in it added at
 *  the end in their own order. Used to hold a sorted list still while the pointer is over
 *  it, so a card doesn't move as it is being clicked. */
export function holdOrder<T>(items: readonly T[], previous: readonly string[], key: (item: T) => string): T[] {
  const place = new Map(previous.map((k, i) => [k, i]));
  const kept: T[] = [];
  const added: T[] = [];
  for (const item of items) (place.has(key(item)) ? kept : added).push(item);
  kept.sort((a, b) => (place.get(key(a)) ?? 0) - (place.get(key(b)) ?? 0));
  return [...kept, ...added];
}
