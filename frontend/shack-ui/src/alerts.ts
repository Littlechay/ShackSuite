import type { Tier } from "./api";

/** The alert sounds the Logbook can play. */
export type SoundId = "calling" | "dxcc" | "country" | "watch";

/** Which sound a station heard or spotted deserves, if any: the watch list first, then a
 *  new country, then another country need. */
export function soundFor(tier: Tier | null | undefined, watch: string | null | undefined): SoundId | null {
  if (watch) return "watch";
  if (tier === "dxcc") return "dxcc";
  if (tier === "dxcc_unconfirmed" || tier === "slot") return "country";
  return null;
}

/** How long before the same station on the same band can sound again. */
export const QUIET_FOR_MS = 15 * 60 * 1000;

/** Remembers which stations have sounded, so each sounds once per band in a while rather than
 *  with every decode or spot. */
export class AlertGate {
  #last = new Map<string, number>();

  /** Whether `key` may sound now; if so, it is remembered. */
  pass(key: string, now = Date.now()): boolean {
    const last = this.#last.get(key);
    if (last !== undefined && now - last < QUIET_FOR_MS) return false;
    this.#last.set(key, now);
    if (this.#last.size > 2000) {
      for (const [k, at] of this.#last) if (now - at >= QUIET_FOR_MS) this.#last.delete(k);
    }
    return true;
  }
}

