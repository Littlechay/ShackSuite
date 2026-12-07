// The forecast line on station cards (DX Cluster and WSJT-X): the chance of your signal
// reaching the station now, on the band it was spotted or heard on, and whether that band has
// been heard on the path in the last half hour.
//
// One coverage map per band and mode (the same one the map's Forecast draws) answers every
// card on that band, so the server is asked once per band and mode every ten minutes, not
// once per station. Live reports are fetched once a minute while any card wants them.

import {
  bandsHeardBetween,
  FORECAST_BANDS,
  gridAt,
  locatorToLatLon,
  type CoverageMap,
  type ForecastMode,
  type PropPath,
} from "@shacksuite/ui";
import { app } from "./state.svelte";

const MAP_MS = 10 * 60_000;
const PATHS_MS = 60_000;
/** Reports count for a path when each end is within this of the path's ends. */
const NEAR_KM = 1000;

export interface CardForecast {
  band: string;
  mode: ForecastMode;
  /** The chance (%) of a usable signal there now. */
  chance: number;
  /** The band was heard on the path (near you to near them) in the last 30 minutes. */
  heard: boolean;
}

/** The forecast's signal for an operating mode: weak-signal digital, CW-like, or voice. */
export function signalFor(mode: string | null | undefined): ForecastMode {
  const m = (mode ?? "").toUpperCase();
  if (/^(FT8|FT4|JT|Q65|MSK|FST4|JS8|WSPR)/.test(m)) return "ft8";
  if (/^(CW|RTTY|PSK|OLIVIA|CONTESTI|DIGI|DATA)/.test(m)) return "cw";
  return "ssb";
}

function km(a: { lat: number; lon: number }, b: { lat: number; lon: number }): number {
  const r = Math.PI / 180;
  const h =
    Math.sin(((b.lat - a.lat) * r) / 2) ** 2 +
    Math.cos(a.lat * r) * Math.cos(b.lat * r) * Math.sin(((b.lon - a.lon) * r) / 2) ** 2;
  return 2 * 6371 * Math.asin(Math.min(1, Math.sqrt(h)));
}

class CardForecasts {
  #maps = $state.raw<Record<string, CoverageMap>>({});
  #asked = new Map<string, number>();
  /** Reports from the last 30 minutes with one end near you. */
  #paths = $state.raw<PropPath[]>([]);
  #pathsAsked = 0;
  #home = "";

  /** The forecast line for a station at `at`, heard on `band` in `mode`; null when there is
   *  nothing to say (no grid square, a band the model doesn't cover, not loaded yet). */
  get(band: string | null | undefined, mode: string | null | undefined, at: { lat: number; lon: number } | null | undefined): CardForecast | null {
    const grid = app.station?.grid_square;
    if (!band || !at || !grid || !app.connected || !FORECAST_BANDS.includes(band)) return null;
    const home = locatorToLatLon(grid);
    if (!home) return null;
    if (grid !== this.#home) {
      // A new home: everything cached is for the old one.
      this.#home = grid;
      this.#asked.clear();
      this.#pathsAsked = 0;
    }
    const signal = signalFor(mode);
    const key = `${band}|${signal}`;
    this.#refresh(key, band, signal);
    this.#refreshPaths(home);
    const map = this.#maps[key];
    const chance = map ? gridAt(map.grid, at.lat, at.lon) : null;
    if (chance === null) return null;
    return { band, mode: signal, chance, heard: bandsHeardBetween(this.#paths, home, at, NEAR_KM).has(band) };
  }

  #refresh(key: string, band: string, signal: ForecastMode) {
    const now = Date.now();
    if (now - (this.#asked.get(key) ?? 0) < MAP_MS) return;
    this.#asked.set(key, now);
    const api = app.api;
    // Asked for after the card is drawn, so no state changes while it is being drawn.
    queueMicrotask(() =>
      void api
        .getCoverage(band, signal, 0)
        .then((map) => {
          if (api === app.api) this.#maps = { ...this.#maps, [key]: map };
        })
        .catch(() => this.#asked.delete(key)),
    );
  }

  #refreshPaths(home: { lat: number; lon: number }) {
    const now = Date.now();
    if (now - this.#pathsAsked < PATHS_MS) return;
    this.#pathsAsked = now;
    const api = app.api;
    queueMicrotask(() =>
      void api
        .getPropPaths({ minutes: 30 })
        .then((paths) => {
          if (api !== app.api) return;
          this.#paths = paths.filter((p) => km(p.tx, home) <= NEAR_KM || km(p.rx, home) <= NEAR_KM);
        })
        .catch(() => {
          this.#pathsAsked = 0;
        }),
    );
  }
}

export const cardForecasts = new CardForecasts();
