import {
  createApi,
  DEFAULT_SERVER_URL,
  type HealthResponse,
  type StationSettings,
} from "@shacksuite/ui";

const URL_KEY = "shacksuite.serverUrl";

function loadServerUrl(): string {
  try {
    return localStorage.getItem(URL_KEY) || DEFAULT_SERVER_URL;
  } catch {
    return DEFAULT_SERVER_URL;
  }
}

export type Connection =
  | { state: "connecting" }
  | { state: "ok"; health: HealthResponse }
  | { state: "down"; message: string };

/** State shared by all screens: which server we talk to, and what we know about it. */
class AppState {
  serverUrl = $state(loadServerUrl());
  api = $derived(createApi(this.serverUrl));
  connection = $state<Connection>({ state: "connecting" });
  station = $state<StationSettings | null>(null);
  /** Bumped whenever the log changes, so the log view reloads. */
  logVersion = $state(0);

  get connected(): boolean {
    return this.connection.state === "ok";
  }

  bumpLog(): void {
    this.logVersion += 1;
  }

  setServerUrl(url: string): void {
    this.serverUrl = url.trim().replace(/\/+$/, "") || DEFAULT_SERVER_URL;
    try {
      localStorage.setItem(URL_KEY, this.serverUrl);
    } catch {
      // Storage unavailable: the setting just won't persist.
    }
    void this.refresh();
  }

  /** Checks the server and, when it is reachable, loads the station settings. */
  async refresh(): Promise<void> {
    const api = this.api;
    const wasConnected = this.connected;
    try {
      const health = await api.health();
      if (api !== this.api) return; // the server URL changed while we were waiting
      this.connection = { state: "ok", health };
      if (!wasConnected) {
        this.station = await api.getStation();
        this.bumpLog();
      }
    } catch (e) {
      if (api !== this.api) return;
      this.connection = { state: "down", message: e instanceof Error ? e.message : String(e) };
    }
  }

  async loadStation(): Promise<void> {
    this.station = await this.api.getStation();
  }
}

export const app = new AppState();
