// Alert sounds: when a station calls this one in WSJT-X, when a new country or another
// country need is heard or spotted, and when a station on the watch list is. Each sound can
// be switched off and has its own volume: a choice for this computer, kept in local storage
// like the theme.

import { AlertGate, soundFor, type Tier } from "@shacksuite/ui";

const KEY = "shacksuite.alerts";

import type { SoundId } from "@shacksuite/ui";
export type { SoundId };

export interface SoundSetting {
  on: boolean;
  /** 0 to 100. */
  volume: number;
}

/** The sounds, in the order they are listed, with what each means and how it goes. */
export const SOUNDS: readonly {
  id: SoundId;
  label: string;
  when: string;
  /** Tones in hertz, played one after another. */
  tones: readonly number[];
  /** Seconds from one tone to the next. */
  step: number;
  on: boolean;
}[] = [
  {
    id: "calling",
    label: "A station calls me",
    when: "in WSJT-X or WS",
    tones: [880, 1320],
    step: 0.18,
    on: true,
  },
  {
    id: "dxcc",
    label: "A new country",
    when: "heard in WSJT-X or spotted on the cluster",
    tones: [660, 880, 1100, 1320],
    step: 0.11,
    on: true,
  },
  {
    id: "country",
    label: "Another country need",
    when: "an unconfirmed country, or a country new on the band or mode",
    tones: [660, 990],
    step: 0.14,
    on: false,
  },
  {
    id: "watch",
    label: "A station on my watch list",
    when: "heard or spotted",
    tones: [1000, 750, 1000, 750],
    step: 0.13,
    on: true,
  },
];

const DEFAULT_VOLUME = 60;

function defaults(): Record<SoundId, SoundSetting> {
  return Object.fromEntries(SOUNDS.map((s) => [s.id, { on: s.on, volume: DEFAULT_VOLUME }])) as Record<
    SoundId,
    SoundSetting
  >;
}

function load(): Record<SoundId, SoundSetting> {
  const out = defaults();
  try {
    const raw = localStorage.getItem(KEY);
    if (!raw) return out;
    const saved = JSON.parse(raw) as { sound?: boolean; sounds?: Partial<Record<SoundId, Partial<SoundSetting>>> };
    // Earlier versions had a single on/off for the calling sound.
    if (typeof saved.sound === "boolean") out.calling.on = saved.sound;
    for (const s of SOUNDS) {
      const v = saved.sounds?.[s.id];
      if (typeof v?.on === "boolean") out[s.id].on = v.on;
      if (typeof v?.volume === "number" && v.volume >= 0 && v.volume <= 100) out[s.id].volume = Math.round(v.volume);
    }
  } catch {
    // Nothing usable saved: the defaults.
  }
  return out;
}

class AlertPrefs {
  sounds = $state(load());

  set(id: SoundId, change: Partial<SoundSetting>): void {
    this.sounds = { ...this.sounds, [id]: { ...this.sounds[id], ...change } };
    try {
      localStorage.setItem(KEY, JSON.stringify({ sounds: this.sounds }));
    } catch {
      // Storage unavailable: the choice lasts until the app closes.
    }
  }

  /** Whether the calling sound is on (kept for the Settings screen's older wording). */
  get sound(): boolean {
    return this.sounds.calling.on;
  }
}

export const alertPrefs = new AlertPrefs();

let context: AudioContext | null = null;

/** Plays a sound at its set volume (or the one given), whether or not it is switched on.
 *  Does nothing if sound can't play. */
export function playSound(id: SoundId, volume = alertPrefs.sounds[id].volume): void {
  const sound = SOUNDS.find((s) => s.id === id);
  if (!sound || volume <= 0) return;
  try {
    context ??= new AudioContext();
    const ctx = context;
    void ctx.resume();
    // Quiet enough not to startle at the default volume.
    const peak = 0.3 * (volume / 100) ** 1.5;
    const start = ctx.currentTime + 0.02;
    sound.tones.forEach((hz, i) => {
      const osc = ctx.createOscillator();
      const gain = ctx.createGain();
      osc.type = "sine";
      osc.frequency.value = hz;
      const t = start + i * sound.step;
      const length = sound.step * 0.85;
      gain.gain.setValueAtTime(0, t);
      gain.gain.linearRampToValueAtTime(peak, t + 0.015);
      gain.gain.exponentialRampToValueAtTime(0.0001, t + length);
      osc.connect(gain).connect(ctx.destination);
      osc.start(t);
      osc.stop(t + length + 0.01);
    });
  } catch {
    // No audio here (or blocked until the window has been clicked): the screen still shows it.
  }
}

/** The calling sound, if it is switched on. */
export function playCallAlert(): void {
  if (alertPrefs.sounds.calling.on) playSound("calling");
}

const gate = new AlertGate();

/** Sounds the right alert for a station heard or spotted, if it deserves one, its sound is
 *  on, and it hasn't sounded on this band lately. */
export function alertForStation(station: {
  call: string;
  band: string | null | undefined;
  tier: Tier | null | undefined;
  watch: string | null | undefined;
}): SoundId | null {
  const id = soundFor(station.tier, station.watch);
  if (!id || !alertPrefs.sounds[id].on) return null;
  if (!gate.pass(`${id}|${station.call}|${station.band ?? ""}`)) return null;
  playSound(id);
  return id;
}
