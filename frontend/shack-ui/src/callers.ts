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

/** The same station, allowing for a prefix or suffix one side has and the other hasn't
 *  (`RA0AF` and `RA0AF/P`, `VK2ABC` and `ZL/VK2ABC`). */
export function sameStation(a: string, b: string): boolean {
  const x = base(a);
  const y = base(b);
  if (!x || !y) return false;
  if (x === y) return true;
  const core = (c: string) => c.split("/").reduce((l, p) => (p.length > l.length ? p : l), "");
  return core(x) === core(y);
}

/** A message ending a contact (`RR73`, `RRR`, `73`): the station is signing off, not calling. */
export function isSignOff(message: string): boolean {
  const words = message.trim().toUpperCase().split(/\s+/);
  return words.slice(2).some((w) => w === "RR73" || w === "RRR" || w === "73");
}

/**
 * Notes a decode if it is a station calling us. Returns the new list (newest first) and
 * whether this caller is new, which is when to sound the alert. None of these are news, as
 * they are a contact going on or ending rather than a station calling: messages from the
 * station being worked (`working`, WSJT-X's DX call), from a station worked moments ago
 * (`finished`), and sign-offs (`RR73`, `73`).
 */
export function noteCaller(
  callers: readonly Caller[],
  decode: WsjtxDecode,
  working: string | null | undefined,
  now: number = Date.now(),
  finished: readonly string[] = [],
): { callers: Caller[]; isNew: boolean } {
  const heard = decode.heard;
  if (!decode.to_me || !heard || decode.off_air) return { callers: [...callers], isNew: false };
  const call = base(heard.call);
  const inContact =
    (working && sameStation(working, call)) || finished.some((f) => sameStation(f, call)) || isSignOff(decode.message);
  if (inContact) {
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

/** Drops callers not heard for a while, the one now being worked, and any just worked. */
export function expireCallers(
  callers: readonly Caller[],
  working: string | null | undefined,
  now: number = Date.now(),
  finished: readonly string[] = [],
): Caller[] {
  const cutoff = now - CALLER_MINUTES * 60_000;
  return callers.filter(
    (c) =>
      c.at >= cutoff && !(working && sameStation(working, c.call)) && !finished.some((f) => sameStation(f, c.call)),
  );
}
