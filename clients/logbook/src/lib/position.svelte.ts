// The station's locator from this computer's position (its GPS, or Windows' location
// service), for portable, mobile and maritime mobile operating. Once now, or followed: while
// following, the station's locator is updated whenever the six-character square changes, and
// the server passes it on to WSJT-X. Whether to follow is a choice per computer.

import { latLonToLocator, type StationSettingsInput } from "@shacksuite/ui";
import { app } from "./state.svelte";

const KEY = "shacksuite.followPosition";

/** The locator for this computer's position, once. */
export function locatorHere(): Promise<string> {
  return new Promise((resolve, reject) => {
    if (!("geolocation" in navigator)) {
      reject(new Error("this computer can't give its position"));
      return;
    }
    navigator.geolocation.getCurrentPosition(
      (p) => resolve(latLonToLocator(p.coords.latitude, p.coords.longitude, 6)),
      (e) => reject(new Error(positionError(e))),
      { enableHighAccuracy: true, timeout: 30_000, maximumAge: 60_000 },
    );
  });
}

function positionError(e: GeolocationPositionError): string {
  switch (e.code) {
    case e.PERMISSION_DENIED:
      return "location is turned off or not allowed (Windows: Settings, Privacy and security, Location)";
    case e.TIMEOUT:
      return "no position yet (a GPS can take a minute or two outdoors)";
    default:
      return "the position isn't available";
  }
}

class PositionFollower {
  following = $state(load());
  /** What happened last: the locator set, or why not. */
  note = $state("");
  #watch: number | null = null;
  #last = "";

  setFollowing(on: boolean): void {
    this.following = on;
    try {
      localStorage.setItem(KEY, on ? "1" : "");
    } catch {
      // Remembering is a convenience only.
    }
    this.sync();
  }

  /** Starts or stops watching, as the setting and the server connection say. */
  sync(): void {
    const want = this.following && app.connected && "geolocation" in navigator;
    if (want && this.#watch === null) {
      this.note = "Waiting for this computer's position…";
      this.#watch = navigator.geolocation.watchPosition(
        (p) => void this.#moved(latLonToLocator(p.coords.latitude, p.coords.longitude, 6)),
        (e) => (this.note = `Can't follow the position: ${positionError(e)}`),
        { enableHighAccuracy: true, maximumAge: 30_000 },
      );
    } else if (!want && this.#watch !== null) {
      navigator.geolocation.clearWatch(this.#watch);
      this.#watch = null;
      this.note = "";
    }
  }

  async #moved(grid: string): Promise<void> {
    const station = app.station;
    if (!station) return;
    if (grid === this.#last || grid.toUpperCase() === (station.grid_square ?? "").toUpperCase()) {
      this.#last = grid;
      this.note = `Following: ${grid}`;
      return;
    }
    this.#last = grid;
    try {
      const input: StationSettingsInput = {
        callsign: station.callsign,
        grid_square: grid,
        qth: station.qth ?? null,
        country: station.country ?? null,
        dxcc: station.dxcc ?? null,
        timezone: station.timezone ?? null,
        station_name: station.station_name ?? null,
      };
      app.station = await app.api.putStation(input);
      this.note = `Following: moved to ${grid}`;
    } catch (e) {
      this.note = `Couldn't update the locator: ${e instanceof Error ? e.message : String(e)}`;
    }
  }
}

function load(): boolean {
  try {
    return localStorage.getItem(KEY) === "1";
  } catch {
    return false;
  }
}

export const position = new PositionFollower();
