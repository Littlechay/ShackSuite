import { decodeInstant, SnrHistory, type SnrSample, type WsjtxDecode } from "@shacksuite/ui";
import { batched } from "./batch";

/** The signal history of every station heard through WSJT-X, for the sparklines on the
 *  WSJT-X station cards. Fed from App's event stream, so it keeps recording whichever screen
 *  is open, and from the server's recent decodes when the Logbook connects. Kept for the
 *  session only.
 *
 *  Signal reports on different bands aren't comparable, so a change of band starts afresh. */
class SnrTrends {
  readonly #history = new SnrHistory();
  #band: string | null = null;
  /** The arrays handed out, one per station, replaced only when that station changes, so a
   *  card redraws its sparkline when its station is heard again and not every second. */
  readonly #copies = new Map<string, readonly SnrSample[]>();
  /** Bumped once per batch of changes; readers depend on it, not on the history itself. */
  rev = $state(0);

  #add(list: readonly WsjtxDecode[], band: string | null): void {
    let changed = false;
    if (band && band !== this.#band) {
      if (this.#band) {
        this.#history.clear();
        this.#copies.clear();
        changed = true;
      }
      this.#band = band;
    }
    const now = new Date();
    for (const d of list) {
      const call = d.heard?.call?.toUpperCase();
      // Off-air decodes are WSJT-X replaying a recording, not stations heard now.
      if (!call || d.off_air) continue;
      if (this.#history.add(call, decodeInstant(d.time, now), d.snr)) {
        this.#copies.delete(call);
        changed = true;
      }
    }
    if (this.#history.prune(now.getTime())) {
      for (const call of this.#copies.keys()) if (this.#history.get(call).length === 0) this.#copies.delete(call);
      changed = true;
    }
    if (changed) this.rev++;
  }

  // A period's decodes arrive together: take them in one go, so cards redraw once a period.
  readonly #incoming = batched<{ decode: WsjtxDecode; band: string | null }>((items) => {
    // A burst normally shares one band; split it into runs in case the band changed mid-burst.
    let run: WsjtxDecode[] = [];
    let band = items[0]?.band ?? null;
    for (const it of items) {
      if (it.band !== band) {
        this.#add(run, band);
        run = [];
        band = it.band;
      }
      run.push(it.decode);
    }
    this.#add(run, band);
  });

  /** A decode just pushed by the server, heard on `band` (from WSJT-X's dial frequency). */
  note(decode: WsjtxDecode, band: string | null): void {
    this.#incoming.push({ decode, band });
  }

  /** The server's recent decodes (any order), when the Logbook (re)connects. */
  load(list: readonly WsjtxDecode[], band: string | null): void {
    this.#add(list, band);
  }

  /** A station's samples, oldest first. Reading this makes the caller redraw on changes. */
  get(call: string): readonly SnrSample[] {
    void this.rev;
    const key = call.toUpperCase();
    let copy = this.#copies.get(key);
    if (!copy) {
      copy = this.#history.get(key).slice();
      this.#copies.set(key, copy);
    }
    return copy;
  }
}

export const snrTrends = new SnrTrends();
