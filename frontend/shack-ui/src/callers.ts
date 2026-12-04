// Stations calling this one: decodes WSJT-X marks as addressed to us (`to_me`), kept for a
// short while so an alert can be shown and the caller picked out on the map.

import type { Position, SpotStatus, WsjtxDecode } from "./api";

/** A caller is forgotten this long after its last message. */
export const CALLER_MINUTES = 2;

export interface Caller {
  call: string;
  /** Its latest message to us, such as `ZL2CH K1ABC FN42`. */
  message: string;
  snr: number;
  /** When WSJT-X decoded it, `HH:MM:SS` UTC. */
  time: string;
  /** When it was last heard (the computer's clock, milliseconds). */
  at: number;
  /** When it first called in this run of calls (for the alert sound, which plays once). */
  since: number;
  grid: string | null;
  country: string | null;
  status: SpotStatus | null;
  position: Position | null;
}

const base = (call: string) => call.trim().toUpperCase();

/**
 * Notes a decode if it is a station calling us. Returns the new list (newest first) and
 * whether this caller is new, which is when to sound the alert. A station already being
 * worked (`working`, WSJT-X's DX call) isn't news: its messages are the QSO going on.
 */
export function noteCaller(
  callers: readonly Caller[],
  decode: WsjtxDecode,
  working: string | null | undefined,
  now: number = Date.now(),
): { callers: Caller[]; isNew: boolean } {
  const heard = decode.heard;
  if (!decode.to_me || !heard || decode.off_air) return { callers: [...callers], isNew: false };
  const call = base(heard.call);
  if (working && base(working) === call) {
    return { callers: callers.filter((c) => c.call !== call), isNew: false };
  }
  const earlier = callers.find((c) => c.call === call);
  const caller: Caller = {
    call,
    message: decode.message,
    snr: decode.snr,
    time: decode.time,
    at: now,
    since: earlier?.since ?? now,
    grid: heard.grid ?? earlier?.grid ?? null,
    country: heard.country ?? earlier?.country ?? null,
    status: heard.status ?? earlier?.status ?? null,
    position: heard.position ?? earlier?.position ?? null,
  };
  return { callers: [caller, ...callers.filter((c) => c.call !== call)], isNew: !earlier };
}

/** Drops callers not heard for a while, and the one now being worked. */
export function expireCallers(
  callers: readonly Caller[],
  working: string | null | undefined,
  now: number = Date.now(),
): Caller[] {
  const cutoff = now - CALLER_MINUTES * 60_000;
  const w = working ? base(working) : null;
  return callers.filter((c) => c.at >= cutoff && c.call !== w);
}
