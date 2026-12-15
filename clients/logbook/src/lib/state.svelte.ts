import { popoutView, sendPrefill } from "./popout";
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
  type SolarIndices,
  type Position,
  type Placed,
  placeStation,
  wsjtDial,
  type Equipment,
  type InUse,
} from "@shacksuite/ui";
import { layout } from "./layoutPrefs.svelte";
import { snrTrends } from "./snrTrend.svelte";

export type TabId =
  | "log"
  | "entry"
  | "cluster"
  | "map"
  | "awards"
  | "dxped"
  | "wsjtx"
  | "radio"
  | "adif"
  | "settings"
  | "help";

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
  /** The bands the station works on (Settings → Station); empty when none are chosen, which
   *  means every band. Band lists, filters and charts show only these. */
  bands = $derived<readonly string[]>(this.station?.bands ?? []);
  /** The station's radios and antennas and what is in use (Settings → Equipment), kept up to
   *  date by the server's `equipment_changed` event. */
  equipment = $state<Equipment | null>(null);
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
  /** The callsign of the last QSO WSJT-X logged, and when, so a form filled from its DX call
   *  can be cleared once it is logged there. */
  wsLogged = $state<{ call: string; at: number } | null>(null);
  /** When the radio started transmitting (milliseconds), while it is. */
  txSince = $state<number | null>(null);
  /** The time, every second while transmitting, for the meter's TX clock. */
  txNow = $state(Date.now());
  /** The sun and geomagnetic indices from NOAA, kept current from the event stream. */
  solar = $state<SolarIndices | null>(null);
  /** Stations calling us in WSJT-X, newest first; forgotten two minutes after they stop. */
  callers = $state<Caller[]>([]);
  /** Stations worked or logged in the last few minutes, and when: their closing messages
   *  (R-10, RR73, 73, repeats) aren't a station calling. */
  #finished = new Map<string, number>();

  /** Notes that a contact with `call` has just ended (WSJT-X moved on, or logged it). */
  noteFinished(call: string | null | undefined, now = Date.now()): void {
    if (call) this.#finished.set(call.trim().toUpperCase(), now);
  }

  /** Stations worked in the last ten minutes. */
  finishedCalls(now = Date.now()): string[] {
    for (const [call, at] of this.#finished) if (now - at > 10 * 60_000) this.#finished.delete(call);
    return [...this.#finished.keys()];
  }

  /** A contact is going on in WSJT-X: it has a DX call and is transmitting or about to. */
  get inQso(): boolean {
    const s = this.wsjtx?.connected ? this.wsjtx.status : null;
    return !!s?.dx_call?.trim() && (s.transmitting || s.tx_enabled);
  }

  /** Where WSJT-X's stations were placed by the server, by callsign (the latest few hundred),
   *  so every screen puts a station in the same place. */
  heardAt = $state.raw<Map<string, Position>>(new Map());

  /** Notes where decoded stations were placed (a period's decodes at a time). */
  noteHeard(list: { call: string; position?: Position | null }[]): void {
    let next: Map<string, Position> | null = null;
    for (const { call, position } of list) {
      if (!position) continue;
      const known = (next ?? this.heardAt).get(call);
      if (known && known.lat === position.lat && known.lon === position.lon && known.source === position.source) continue;
      next ??= new Map(this.heardAt);
      next.delete(call);
      next.set(call, position);
    }
    if (!next) return;
    // Keep the newest 500.
    while (next.size > 500) next.delete(next.keys().next().value!);
    this.heardAt = next;
  }

  /** Where a station is, worked out the same way everywhere (see `placeStation`). */
  place(call: string, grid?: string | null, entity?: { lat: number; lon: number } | null): Placed | null {
    return placeStation({ heard: this.heardAt.get(call.toUpperCase()), grid, entity });
  }

  /** Where the station being worked is: from its decodes, else WSJT-X's DX Grid. */
  get workingPlace(): Placed | null {
    const call = this.working?.toUpperCase();
    return call ? this.place(call, this.wsjtx?.status?.dx_grid) : null;
  }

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

  /** Starts a QSO with the given station: in the operating panel when it is shown (so the
   *  list stays in view), otherwise on the New QSO screen. */
  logSpot(prefill: EntryPrefill): void {
    // A screen in its own window passes the QSO to the main window's log form.
    if (popoutView) {
      sendPrefill(prefill);
      return;
    }
    this.prefill = prefill;
    const shown = this.tab === "log" ? layout.panel && layout.panelOnLog : layout.panel;
    if (!shown) this.tab = "entry";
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

  /** Whether WSJT-X is transmitting, or about to (Enable Tx is on). */
  get wsjtxTx(): boolean {
    const s = this.wsjtx?.connected ? this.wsjtx.status : null;
    return !!s && (s.transmitting || s.tx_enabled);
  }

  /** Sets WSJT-X up to work a spotted FT8 or FT4 station: the radio to the usual dial
   *  frequency, WSJT-X to the mode, the station as its DX Call, and Rx on its signal. */
  async workInWsjtx(spot: { dx_call: string; freq_khz: number; mode?: string | null }): Promise<void> {
    const program = this.wsjtx?.program || "WSJT-X";
    const mode = (spot.mode ?? "").toUpperCase();
    const dial = wsjtDial(spot.freq_khz, mode);
    try {
      if (dial && this.rig?.link === "connected") {
        await this.api.tuneRig({ freq_hz: dial.dialHz, mode });
      }
      await this.api.configureWsjtx({
        mode,
        dx_call: spot.dx_call,
        dx_grid: "",
        rx_df: dial?.rxDf ?? null,
        generate_messages: true,
      });
      this.showNotice(
        `Set ${program} up for ${spot.dx_call}: ${mode}${dial ? `, ${(dial.dialHz / 1e6).toFixed(3)} MHz, Rx ${dial.rxDf} Hz` : ""}. Enable Tx to call.`,
        8,
      );
    } catch (e) {
      const why = e instanceof ApiError || e instanceof Error ? e.message : String(e);
      this.showNotice(`Couldn't set ${program} up: ${why}`, 10, true);
    }
  }

  async stopWsjtx(afterThisOne = false): Promise<void> {
    const program = this.wsjtx?.program || "WSJT-X";
    try {
      await this.api.haltWsjtx(afterThisOne);
      this.showNotice(
        afterThisOne
          ? `Asked ${program} to stop after this transmission (Enable Tx off).`
          : `Asked ${program} to stop transmitting (Halt Tx). If it carries on, tick Accept UDP requests in ${program}'s Settings, Reporting.`,
        8,
      );
    } catch (e) {
      const why = e instanceof ApiError || e instanceof Error ? e.message : String(e);
      this.showNotice(`Couldn't stop ${program}: ${why}`, 10, true);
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
        api
          .getEquipment()
          .then((e) => {
            if (api === this.api) this.equipment = e;
          })
          .catch(() => {});
        api
          .getWsjtxDecodes()
          .then((list) => {
            if (api !== this.api) return;
            this.noteHeard(list.flatMap((d) => (d.heard ? [d.heard] : [])));
            // The band isn't known yet at this point; the first live decode sets it.
            snrTrends.load(list, null);
          })
          .catch(() => {});
        api
          .getSolar()
          .then((s) => {
            if (api === this.api) this.solar = s;
          })
          .catch(() => {});
      }
    } catch (e) {
      if (api !== this.api) return;
      this.connection = { state: "down", message: e instanceof Error ? e.message : String(e) };
    }
  }

  /** Changes what is in use (radio, power, the antenna on a band); every Logbook follows. */
  async useEquipment(inUse: Partial<InUse>): Promise<void> {
    // The server takes the radio and power as sent, so send what is in use with the change.
    const now = this.equipment?.in_use;
    const next: InUse = {
      radio: "radio" in inUse ? inUse.radio : (now?.radio ?? null),
      power_w: "power_w" in inUse ? inUse.power_w : (now?.power_w ?? null),
      antennas: inUse.antennas ?? {},
    };
    try {
      this.equipment = await this.api.putEquipmentInUse(next);
    } catch (e) {
      this.showNotice(`Couldn't change the equipment in use: ${e instanceof Error ? e.message : String(e)}`, 10, true);
    }
  }

  async loadStation(): Promise<void> {
    this.station = await this.api.getStation();
  }
}

export const app = new AppState();
