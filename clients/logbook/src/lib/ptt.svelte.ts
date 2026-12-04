// Push to talk from the keyboard or the Radio screen's button.
//
// Holding the PTT key (the backquote, `, unless changed) keys the radio; letting go unkeys
// it. The server treats each request as a three-second lease, so while the key is held the
// request is repeated every second: if this window closes or loses the server, the radio is
// unkeyed within three seconds. Leaving the window (switching to another program) unkeys at
// once, because the key's release would otherwise never be seen.

import { app } from "./state.svelte";

const KEY = "shacksuite.ptt";
const RENEW_MS = 1000;

interface Stored {
  enabled: boolean;
  /** `KeyboardEvent.code` of the key, such as `Backquote`. */
  code: string;
}

function load(): Stored {
  try {
    const raw = localStorage.getItem(KEY);
    if (raw) {
      const s = JSON.parse(raw) as Partial<Stored>;
      return { enabled: s.enabled !== false, code: typeof s.code === "string" && s.code ? s.code : "Backquote" };
    }
  } catch {
    // Fall through to the defaults.
  }
  return { enabled: true, code: "Backquote" };
}

/** A key's name for people: `Backquote` is shown as `, `F12` as F12. */
export function keyName(code: string): string {
  const named: Record<string, string> = {
    Backquote: "` (backquote)",
    Space: "Space",
    ScrollLock: "Scroll Lock",
    Pause: "Pause",
    Insert: "Insert",
    ContextMenu: "Menu",
  };
  if (named[code]) return named[code]!;
  if (code.startsWith("Key")) return code.slice(3);
  if (code.startsWith("Digit")) return code.slice(5);
  if (code.startsWith("Numpad")) return `Keypad ${code.slice(6)}`;
  return code;
}

class Ptt {
  enabled = $state(load().enabled);
  code = $state(load().code);
  /** This window is holding the radio keyed. */
  holding = $state(false);
  /** Waiting for a key to be pressed to become the PTT key. */
  choosing = $state(false);
  #timer: ReturnType<typeof setInterval> | undefined;

  save(): void {
    try {
      localStorage.setItem(KEY, JSON.stringify({ enabled: this.enabled, code: this.code }));
    } catch {
      // Storage unavailable: the choice lasts until the app closes.
    }
  }

  setEnabled(on: boolean): void {
    this.enabled = on;
    if (!on) this.release();
    this.save();
  }

  /** Keys the radio and keeps it keyed until [`release`]. */
  press(): void {
    if (this.holding) return;
    if (app.rig?.link !== "connected") {
      app.showNotice("The radio isn't connected, so PTT does nothing.", 10, true);
      return;
    }
    this.holding = true;
    const renew = () =>
      app.api.setRigPtt(true).catch((e: unknown) => {
        this.release();
        app.showNotice(`PTT: ${e instanceof Error ? e.message : String(e)}`, 10, true);
      });
    void renew();
    this.#timer = setInterval(() => void renew(), RENEW_MS);
  }

  release(): void {
    if (!this.holding) return;
    this.holding = false;
    clearInterval(this.#timer);
    void app.api.setRigPtt(false).catch(() => {
      // The lease runs out on its own within three seconds.
    });
  }

  /** Window key handlers: hold the PTT key to transmit. */
  keydown = (event: KeyboardEvent): void => {
    if (this.choosing) {
      event.preventDefault();
      if (event.code !== "Escape") this.code = event.code;
      this.choosing = false;
      this.save();
      return;
    }
    if (!this.enabled || event.code !== this.code || event.ctrlKey || event.altKey || event.metaKey) return;
    // The key is for PTT, not for typing, even in a text box.
    event.preventDefault();
    if (!event.repeat) this.press();
  };

  keyup = (event: KeyboardEvent): void => {
    if (event.code === this.code) this.release();
  };

  /** Leaving the window: the key's release won't be seen, so let go now. */
  blur = (): void => this.release();
}

export const ptt = new Ptt();
