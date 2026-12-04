// The alert when a station calls this one in WSJT-X: whether to play a sound, and the sound.
// A choice for this computer, kept in local storage like the theme.

const KEY = "shacksuite.alerts";

class AlertPrefs {
  sound = $state(load());

  setSound(on: boolean): void {
    this.sound = on;
    try {
      localStorage.setItem(KEY, JSON.stringify({ sound: on }));
    } catch {
      // Storage unavailable: the choice lasts until the app closes.
    }
  }
}

function load(): boolean {
  try {
    const raw = localStorage.getItem(KEY);
    return raw ? JSON.parse(raw).sound !== false : true;
  } catch {
    return true;
  }
}

export const alertPrefs = new AlertPrefs();

let context: AudioContext | null = null;

/** Two short rising tones, quiet enough not to startle. Does nothing if sound can't play. */
export function playCallAlert(): void {
  try {
    context ??= new AudioContext();
    const ctx = context;
    void ctx.resume();
    const start = ctx.currentTime + 0.02;
    [880, 1320].forEach((hz, i) => {
      const osc = ctx.createOscillator();
      const gain = ctx.createGain();
      osc.type = "sine";
      osc.frequency.value = hz;
      const t = start + i * 0.18;
      gain.gain.setValueAtTime(0, t);
      gain.gain.linearRampToValueAtTime(0.15, t + 0.015);
      gain.gain.exponentialRampToValueAtTime(0.0001, t + 0.15);
      osc.connect(gain).connect(ctx.destination);
      osc.start(t);
      osc.stop(t + 0.16);
    });
  } catch {
    // No audio here (or blocked until the window has been clicked): the alert band still shows.
  }
}
