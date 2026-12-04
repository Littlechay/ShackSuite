import {
  ApiError,
  createApi,
  DEFAULT_SERVER_URL,
  type EntryPrefill,
  type HealthResponse,
  type Qso,
  type StationSettings,
  type WsjtxLink,
  type Caller,
  type RigState,
} from "@shacksuite/ui";

export type TabId = "log" | "entry" | "cluster" | "map" | "wsjtx" | "radio" | "adif" | "settings" | "help";

/** A place in the manual: a chapter, and a heading's anchor in it. */
export interface HelpPlace {
  chapter: string;
  anchor: string | null;
}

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
  /** The screen being shown. */
  tab = $state<TabId>("log");
  /** Where the manual is open, or null for its first chapter. */
  help = $state<HelpPlace | null>(null);
  /** The tab Help was opened from, for F1 to go back to. */
  helpReturn = $state<TabId>("log");

  /** The link to WSJT-X (or WS), kept current from the event stream. */
  wsjtx = $state<WsjtxLink | null>(null);
  /** The radio, kept current from the event stream; null until first heard. */
  rig = $state<RigState | null>(null);
  /** Stations calling us in WSJT-X, newest first; forgotten two minutes after they stop. */
  callers = $state<Caller[]>([]);

  /** The station WSJT-X is working (its DX call), if any. */
  get working(): string | null {
    return this.wsjtx?.connected ? this.wsjtx.status?.dx_call?.trim() || null : null;
  }

  /** Details for the entry form to pick up, set when logging a spotted station. */
  prefill = $state<EntryPrefill | null>(null);

  /** The QSO being edited in the entry form, if any. */
  editing = $state<Qso | null>(null);

  /** A short message to show at the top of the screen, such as a QSO logged by WSJT-X. */
  notice = $state<string | null>(null);
  /** Whether the notice reports a problem. */
  noticeIsError = $state(false);
  private noticeTimer: ReturnType<typeof setTimeout> | undefined;

  /** Whether the server is reachable. Derived, so screens that depend on it re-run only when
   *  it actually changes, not each time the periodic health check stores a fresh result. */
  connected = $derived(this.connection.state === "ok");

  /** Opens the manual at a chapter, and optionally a heading in it. */
  openHelp(chapter: string, anchor: string | null = null): void {
    if (this.tab !== "help") this.helpReturn = this.tab;
    this.help = { chapter, anchor };
    this.tab = "help";
  }

  /** Leaves the manual for the tab it was opened from. */
  closeHelp(): void {
    this.tab = this.helpReturn === "help" ? "log" : this.helpReturn;
  }

  /** Tunes the radio, as for a spot, and says what happened. */
  async tune(freqHz: number, mode?: string | null, label?: string): Promise<boolean> {
    try {
      await this.api.tuneRig({ freq_hz: Math.round(freqHz), mode: mode || null });
      const what = `${(freqHz / 1e6).toFixed(4).replace(/0+$/, "").replace(/\.$/, "")} MHz${mode ? ` ${mode}` : ""}`;
      this.showNotice(`Tuned to ${label ? `${label}: ` : ""}${what}`);
      return true;
    } catch (e) {
      this.showNotice(`Couldn't tune: ${e instanceof Error ? e.message : String(e)}`, 10, true);
      return false;
    }
  }

  /** Opens the entry form ready to log the given station. */
  logSpot(prefill: EntryPrefill): void {
    this.prefill = prefill;
    this.tab = "entry";
  }

  /** Opens the entry form to change an existing QSO. */
  editQso(qso: Qso): void {
    this.editing = qso;
    this.prefill = null;
    this.tab = "entry";
  }

  /** Leaves the edit form for the log. */
  finishEdit(): void {
    this.editing = null;
    this.tab = "log";
  }

  showNotice(text: string, seconds = 8, error = false): void {
    this.notice = text;
    this.noticeIsError = error;
    clearTimeout(this.noticeTimer);
    this.noticeTimer = setTimeout(() => (this.notice = null), seconds * 1000);
  }

  /** Asks WSJT-X (or WS) to call a station it has decoded, and says what happened. */
  async callInWsjtx(call: string): Promise<void> {
    try {
      const r = await this.api.callInWsjtx(call);
      const program = r.program || "WSJT-X";
      if (r.calling) {
        this.showNotice(
          `Asked ${program} to call ${call}, answering “${r.message}”. If nothing happens, tick ` +
            `Accept UDP requests in ${program}'s Settings, Reporting.`,
          12,
        );
      } else {
        this.showNotice(
          `Asked ${program} to reply to ${call} (“${r.message}”). ${call} isn't calling CQ, so ` +
            `${program} only sets the reply up: enable Tx there to send it.`,
          12,
        );
      }
    } catch (e) {
      const why = e instanceof ApiError || e instanceof Error ? e.message : String(e);
      this.showNotice(`Couldn't call ${call}: ${why}`, 10, true);
    }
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
