import type { Spot } from "./api";
import { NEEDED_TIERS, needPasses, tierFromStatus, type NeedFilter } from "./needs";

/** Which spots to show. Empty lists and blank text mean "no restriction". */
export interface SpotFilter {
  /** Only these bands, for instance `["20m", "40m"]`. */
  bands?: readonly string[];
  /** Only these modes. */
  modes?: readonly string[];
  /** A callsign or pattern (`VP8*`, `G4?BC`); without wildcards it matches the start. */
  call?: string;
  /** Only spots from the last this-many minutes. */
  maxAgeMinutes?: number;
  limit?: number;
}

/** Builds the query string for listing spots. */
export function spotsQuery(filter: SpotFilter = {}): string {
  const params = new URLSearchParams();
  if (filter.bands?.length) params.set("band", filter.bands.join(","));
  if (filter.modes?.length) params.set("mode", filter.modes.join(","));
  if (filter.call?.trim()) params.set("call", filter.call.trim().toUpperCase());
  if (filter.maxAgeMinutes !== undefined) params.set("max_age_minutes", String(filter.maxAgeMinutes));
  if (filter.limit !== undefined) params.set("limit", String(filter.limit));
  const text = params.toString();
  return text ? `?${text}` : "";
}

/** Turns a callsign pattern into a regular expression that matches like the server does. */
function callPattern(pattern: string): RegExp {
  const text = pattern.trim().toUpperCase();
  const escaped = text.replace(/[.+^${}()|[\]\\]/g, "\\$&").replace(/\*/g, ".*").replace(/\?/g, ".");
  return new RegExp(text.includes("*") || text.includes("?") ? `^${escaped}$` : `^${escaped}`);
}

/** Whether a spot passes the filter's band, mode and callsign tests (age and limit are the
 *  server's business). Used to decide whether a spot arriving live belongs in the list. */
export function spotMatches(spot: Spot, filter: SpotFilter): boolean {
  if (filter.bands?.length && !(spot.band && filter.bands.includes(spot.band))) return false;
  if (filter.modes?.length && !(spot.mode && filter.modes.includes(spot.mode))) return false;
  if (filter.call?.trim() && !callPattern(filter.call).test(spot.dx_call)) return false;
  return true;
}

/** How a spot's status is shown, in the terms hunters use. */
export const STATUS_LABEL: Record<Spot["status"], string> = {
  atno: "ATNO",
  new_band: "New band",
  new_mode: "New mode",
  new_call: "New call",
  worked: "Worked",
  confirmed: "Confirmed",
};

/** Which spots to show, by what they would add. */
export type StatusFilter = NeedFilter;

/** The spot's tier (worked out from its status if the server sent none). */
export function spotTier(spot: Spot) {
  return spot.tier ?? tierFromStatus(spot.status);
}

/** Whether the spot is new or unconfirmed for an award: the ones worth stopping for. */
export function isNeeded(spot: Spot): boolean {
  return NEEDED_TIERS.includes(spotTier(spot));
}

/** Whether to show a spot given the status filter. */
export function statusPasses(spot: Spot, show: StatusFilter): boolean {
  return needPasses(spotTier(spot), spot.status, show);
}

/** Why a spot's callsign may be a misreading, in words (see the server's `Spot.suspect`). */
export function suspectText(reason: string): string {
  switch (reason) {
    case "not_a_callsign":
      return "not a possible callsign";
    case "one_skimmer":
      return "only one skimmer has heard it";
    default:
      return reason;
  }
}

/** `HH:MM` (UTC) from a spot's ISO timestamp. */
export function spotClock(spot: Spot): string {
  return spot.spot_time.slice(11, 16);
}

/** What the entry form needs to start a QSO from a spot. */
export interface EntryPrefill {
  callsign: string;
  /** Frequency in MHz, as the entry form shows it. */
  freq: string;
  band?: string;
  mode?: string;
  submode?: string;
  grid?: string;
}

/** Entry-form values for logging a spotted station. The spot's mode is only a guess taken
 *  from its comment, so an unknown one is left for the operator. */
export function spotToEntry(spot: Spot): EntryPrefill {
  const prefill: EntryPrefill = {
    callsign: spot.dx_call,
    freq: String(Number((spot.freq_khz / 1000).toFixed(6))),
  };
  if (spot.band) prefill.band = spot.band;
  const mode = spot.mode?.toUpperCase();
  if (mode === "PSK31" || mode === "PSK63") {
    prefill.mode = "PSK";
    prefill.submode = mode;
  } else if (mode) {
    prefill.mode = mode;
  }
  return prefill;
}
