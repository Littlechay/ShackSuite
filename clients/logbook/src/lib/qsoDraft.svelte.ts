// The QSO being entered. There is one for new QSOs, shared by the operating panel and the
// New QSO screen, so typing in one shows in the other; editing a logged QSO uses one of its
// own. It looks the callsign up on QRZ, checks it against the log (what it would add, its
// entity's band and mode slots, earlier QSOs), follows the radio and the clock, and logs.

import {
  ApiError,
  applyLookup,
  bandForFreq,
  COMMON_MODES,
  defaultRst,
  detailsFromLog,
  fillFromLog,
  logModeFor,
  pastContacts,
  lookupWorthy,
  normaliseDate,
  normaliseTime,
  utcDate,
  utcTime,
  type CallsignInfo,
  type ContactFields,
  type EntryPrefill,
  type Qso,
  type QsoData,
  type StationCheck,
  qsoEquipment,
} from "@shacksuite/ui";
import { untrack } from "svelte";
import { app } from "./state.svelte";

export type LookupState = "idle" | "looking" | "found" | "missing" | "off" | "failed";

export class QsoDraft {
  // Contact details, cleared after each QSO.
  callsign = $state("");
  name = $state("");
  qth = $state("");
  grid = $state("");
  country = $state("");
  comment = $state("");

  // Operating conditions, kept between QSOs.
  band = $state("20m");
  freq = $state("");
  mode = $state("SSB");
  submode = $state("");
  rstSent = $state("59");
  rstRcvd = $state("59");
  power = $state("");

  /** Following the clock until a time is typed. */
  live = $state(true);
  date = $state(utcDate());
  time = $state(utcTime());

  problems = $state<string[]>([]);
  logged = $state<string | null>(null);
  busy = $state(false);

  /** What the latest QRZ lookup found. */
  info = $state<CallsignInfo | null>(null);
  lookup = $state<LookupState>("idle");
  lookupMessage = $state("");
  /** The callsign the last lookup was for, so it isn't repeated. */
  lookedUp = $state("");
  /** What the last lookup put in the form, so a later one can replace it but not typing. */
  #filled: Partial<ContactFields> = {};
  #lookupTimer: ReturnType<typeof setTimeout> | undefined;

  /** The callsign checked against the log, for the band and mode in the form. */
  check = $state<StationCheck | null>(null);
  #checkTimer: ReturnType<typeof setTimeout> | undefined;
  #checkFor = "";

  /** Band, frequency and mode follow the radio until one is changed by hand. */
  followRadio = $state(true);
  /** The QSO being changed, when editing rather than logging a new one. */
  editing = $state<Qso | null>(null);
  /** Bumped to ask whichever view shows this draft to put the cursor in the callsign. */
  focusTick = $state(0);

  /** Earlier QSOs with exactly this callsign, newest first (for the worked-before list, and
   *  to fill in the station's details when QRZ.com can't). `previousFor` is the callsign they
   *  are for. */
  previous = $state.raw<Qso[]>([]);
  previousFor = $state("");
  /** The country was filled from the Country Files (nothing else knew it). */
  countryFromCty = $state(false);
  /** Which fields were filled from the log rather than QRZ.com. */
  fromLog = $state<(keyof ContactFields)[]>([]);

  /** A DX call the operator cleared: not put back in the form until WSJT-X changes it. */
  #ignoredWorking = "";

  /** The callsign put in from WSJT-X's DX Call (the station being worked there), while the
   *  form still holds it. WSJT-X logs that QSO itself; the form shows its details. */
  fromWorking = $state("");

  /** The form holds the station WSJT-X is working, which logs the QSO itself: the form only
   *  shows its details (lookup, worked before, the forecast), read-only, and isn't logged
   *  from here. Clear gives the form back for a QSO by hand. */
  get wsOwned(): boolean {
    return !this.editing && !!this.fromWorking && this.callsign.trim().toUpperCase() === this.fromWorking;
  }

  /** Following the radio right now: connected, tuned, and not overridden. */
  get radioLive(): boolean {
    return !this.editing && this.followRadio && app.rig?.link === "connected" && !!app.rig.freq_hz;
  }

  /** With no radio link, following WSJT-X's dial frequency and mode instead. */
  get wsjtxLive(): boolean {
    return (
      !this.editing &&
      this.followRadio &&
      app.rig?.link !== "connected" &&
      !!app.wsjtx?.connected &&
      !!app.wsjtx.status?.dial_freq_hz
    );
  }

  /** `live` drafts follow the clock and the radio, and pick up spots sent to be logged. */
  constructor(live: boolean) {
    if (!live) {
      this.live = false;
      return;
    }
    $effect.root(() => {
      $effect(() => {
        if (!this.live) return;
        const tick = () => {
          const now = new Date();
          this.date = utcDate(now);
          this.time = utcTime(now);
        };
        tick();
        const id = setInterval(tick, 1000);
        return () => clearInterval(id);
      });

      // While the radio is connected, band, frequency and mode come from it. A data mode on
      // the radio (PKTUSB) can't say which mode (FT8, RTTY…), so the log mode is kept.
      $effect(() => {
        if (!this.radioLive) return;
        const hz = app.rig?.freq_hz;
        const rigMode = app.rig?.rig_mode;
        const rigBand = app.rig?.band;
        // WSJT-X on the same frequency knows the mode the radio can't (FT8 rather than USB).
        const ws = app.wsjtx?.connected ? app.wsjtx.status : null;
        const wsMode = ws && Math.abs(ws.dial_freq_hz - (hz ?? 0)) < 3000 ? ws.mode.toUpperCase() : "";
        if (!hz) return;
        untrack(() => {
          this.freq = (hz / 1e6).toFixed(6).replace(/0+$/, "").replace(/\.$/, "");
          const b = rigBand ?? bandForFreq(hz / 1e6);
          if (b) this.band = b;
          const fromRadio = COMMON_MODES.includes(wsMode) ? { mode: wsMode, submode: null } : logModeFor(rigMode);
          if (fromRadio) {
            if (this.mode !== fromRadio.mode) this.changeMode(fromRadio.mode);
            this.submode = fromRadio.submode ?? "";
          }
        });
      });

      // No radio link, but WSJT-X is running: its dial frequency and mode, which change only
      // when the operator changes band or mode there.
      $effect(() => {
        if (!this.wsjtxLive) return;
        const hz = app.wsjtx?.status?.dial_freq_hz;
        const mode = app.wsjtx?.status?.mode?.toUpperCase() ?? "";
        if (!hz) return;
        untrack(() => {
          this.freq = (hz / 1e6).toFixed(6).replace(/0+$/, "").replace(/\.$/, "");
          const b = bandForFreq(hz / 1e6);
          if (b) this.band = b;
          if (COMMON_MODES.includes(mode) && this.mode !== mode) this.changeMode(mode);
        });
      });

      // The station being worked in WSJT-X fills the form, so its callbook details, its
      // check against the log and its distance show while working it, unless the operator is
      // busy with another contact here.
      $effect(() => {
        const call = app.working?.toUpperCase() ?? "";
        const grid = app.wsjtx?.status?.dx_grid?.trim() ?? "";
        untrack(() => this.followWorking(call, grid));
      });
      // WSJT-X logged it: the form is done with.
      $effect(() => {
        const logged = app.wsLogged;
        untrack(() => {
          if (logged && this.fromWorking && logged.call === this.fromWorking) {
            this.clear();
            this.fromWorking = "";
          }
        });
      });

      // A spot or decode sent to be logged (see app.logSpot)
      $effect(() => {
        const spotted = app.prefill;
        if (!spotted) return;
        untrack(() => {
          app.prefill = null;
          this.prefillFrom(spotted);
        });
      });

      // The station check follows the band and mode as they change.
      $effect(() => {
        void [this.band, this.mode];
        untrack(() => {
          if (this.check) this.scheduleCheck(0);
        });
      });

      // The log changed (a QSO was logged here or elsewhere): check again.
      $effect(() => {
        void app.logVersion;
        untrack(() => {
          if (this.callsign) this.scheduleCheck(300, true);
        });
      });
    });
  }

  /** Starts a QSO with a spotted or decoded station: its call, frequency and mode. */
  prefillFrom(spotted: EntryPrefill): void {
    this.fromWorking = "";
    this.callsign = spotted.callsign;
    this.name = this.qth = this.country = this.comment = "";
    this.grid = spotted.grid ?? "";
    this.freq = spotted.freq;
    if (spotted.band) this.band = spotted.band;
    if (spotted.mode && COMMON_MODES.includes(spotted.mode)) this.changeMode(spotted.mode);
    this.submode = spotted.submode ?? "";
    this.live = true;
    this.logged = null;
    this.problems = [];
    this.clearLookup();
    this.#filled = spotted.grid ? { grid: spotted.grid } : {};
    void this.runLookup();
    this.scheduleCheck(0);
    // The spot's frequency and mode stand, whatever the radio says.
    this.followRadio = false;
    this.focusTick++;
  }

  /** Puts WSJT-X's DX call in the form, if the form is free: empty, or holding the station
   *  WSJT-X was working before. A grid WSJT-X has for it is kept; QRZ.com fills the rest. */
  followWorking(call: string, grid: string): void {
    if (this.editing) return;
    // Cleared (or logged): that DX call is left alone until WSJT-X moves on to another.
    if (this.#ignoredWorking && call !== this.#ignoredWorking) this.#ignoredWorking = "";
    if (call && call === this.#ignoredWorking) return;
    const typed = this.callsign.trim().toUpperCase();
    if (typed && typed !== this.fromWorking) return;
    if (!call) {
      // WSJT-X stopped working it without logging: leave what is there for the operator.
      return;
    }
    if (call === typed) {
      if (grid && !this.grid) {
        this.grid = grid;
        this.#filled = { ...this.#filled, grid };
        this.scheduleCheck(0, true);
      }
      return;
    }
    this.callsign = call;
    this.name = this.qth = this.country = this.comment = "";
    this.grid = grid;
    // The report WSJT-X is sending; the one received comes in its own time.
    const report = app.wsjtx?.status?.report?.trim();
    this.rstSent = report || defaultRst(this.mode);
    this.rstRcvd = defaultRst(this.mode);
    this.logged = null;
    this.problems = [];
    this.clearLookup();
    this.#filled = grid ? { grid } : {};
    this.fromWorking = call;
    void this.runLookup();
    this.scheduleCheck(0);
  }

  /** Shows a logged QSO for changing. */
  startEdit(qso: Qso): void {
    this.editing = qso;
    this.callsign = qso.callsign ?? "";
    this.name = qso.name ?? "";
    this.qth = qso.qth ?? "";
    this.grid = qso.grid ?? "";
    this.country = qso.country ?? "";
    this.comment = qso.comment ?? "";
    this.band = qso.band ?? "";
    this.freq = qso.freq?.toString() ?? "";
    this.mode = qso.mode ?? "SSB";
    this.submode = qso.submode ?? "";
    this.rstSent = qso.rst_sent ?? "";
    this.rstRcvd = qso.rst_rcvd ?? "";
    this.power = qso.tx_power?.toString() ?? "";
    this.date = qso.qso_date ?? "";
    this.time = (qso.time_on ?? "").slice(0, 5);
    this.live = false;
    this.logged = null;
    this.problems = [];
  }

  async runLookup(refresh = false): Promise<void> {
    clearTimeout(this.#lookupTimer);
    const call = this.callsign.trim().toUpperCase();
    if (this.editing || !lookupWorthy(call) || (call === this.lookedUp && !refresh)) return;
    this.lookedUp = call;
    this.lookup = "looking";
    let found: CallsignInfo | null = null;
    try {
      found = await app.api.lookupCallsign(call, refresh);
      this.lookup = "found";
    } catch (e) {
      const status = e instanceof ApiError ? e.status : 0;
      this.lookup = status === 404 ? "missing" : status === 409 ? "off" : "failed";
      this.lookupMessage = e instanceof Error ? e.message : String(e);
    }
    // Typing moved on while QRZ was answering: this answer is for an older callsign.
    if (this.callsign.trim().toUpperCase() !== call) return;
    this.info = found;
    // No answer leaves the fields as they are: what came from WSJT-X, a spot or the log
    // stays.
    if (!found) {
      this.#fillFromLog();
      return;
    }
    const result = applyLookup(
      { name: this.name, qth: this.qth, grid: this.grid, country: this.country },
      this.#filled,
      found,
    );
    ({ name: this.name, qth: this.qth, grid: this.grid, country: this.country } = result.fields);
    this.#filled = result.filled;
    this.fromLog = [];
    if (result.fields.country) this.countryFromCty = false;
    this.#fillFromLog();
    // QRZ.com had no country and cleared the Country Files' one: put it back.
    const entity = this.check?.entity?.name;
    if (!this.country && entity && this.check?.call === call) {
      this.country = entity;
      this.#filled = { ...this.#filled, country: entity };
      this.countryFromCty = true;
    }
  }

  /** Fills what QRZ.com didn't (or couldn't) from the station's earlier QSOs. */
  #fillFromLog(): void {
    const call = this.callsign.trim().toUpperCase();
    if (this.editing || !call || this.previousFor !== call || this.previous.length === 0) return;
    const current = { name: this.name, qth: this.qth, grid: this.grid, country: this.country };
    const result = fillFromLog(current, this.#filled, detailsFromLog(this.previous));
    const added = (["name", "qth", "grid", "country"] as const).filter((k) => result.fields[k] !== current[k]);
    if (!added.length) return;
    ({ name: this.name, qth: this.qth, grid: this.grid, country: this.country } = result.fields);
    this.#filled = result.filled;
    this.fromLog = [...this.fromLog, ...added];
  }

  /** Loads the earlier QSOs with the callsign (once per callsign, or again when the log
   *  changes). */
  async #loadPrevious(call: string, force: boolean): Promise<void> {
    if (call === this.previousFor && !force) return;
    if (call !== this.previousFor) {
      this.previous = [];
      this.fromLog = [];
    }
    try {
      // The server matches the start of the callsign; pastContacts keeps exact matches.
      const list = await app.api.listQsos(200, 0, { call });
      if (this.callsign.trim().toUpperCase() !== call) return;
      this.previous = pastContacts(list.items, call);
      this.previousFor = call;
      this.#fillFromLog();
    } catch {
      // No list: the form works without it.
    }
  }

  /** Checks the callsign against the log after `delay` ms (unless already done for it). */
  scheduleCheck(delay = 350, force = false): void {
    clearTimeout(this.#checkTimer);
    const call = this.callsign.trim().toUpperCase();
    if (this.editing || !lookupWorthy(call)) {
      this.check = null;
      this.#checkFor = "";
      this.previous = [];
      this.previousFor = "";
      return;
    }
    const key = `${call}|${this.band}|${this.mode}`;
    if (key === this.#checkFor && !force) return;
    this.#checkTimer = setTimeout(async () => {
      this.#checkFor = key;
      void this.#loadPrevious(call, force);
      try {
        const result = await app.api.checkStation(call, this.band, this.mode, this.grid);
        if (this.callsign.trim().toUpperCase() === call) {
          this.check = result;
          // With no country from QRZ.com or the log, the Country Files name it.
          const entity = result.entity?.name;
          if (entity && !this.country.trim()) {
            this.country = entity;
            this.#filled = { ...this.#filled, country: entity };
            this.countryFromCty = true;
          }
        }
      } catch {
        // No check (the server is down, or too old): the form works without it.
        this.check = null;
      }
    }, delay);
  }

  /** The callsign was typed: look it up once typing pauses. */
  callsignTyped(): void {
    this.callsign = this.callsign.toUpperCase();
    if (this.callsign.trim() !== this.fromWorking) this.fromWorking = "";
    clearTimeout(this.#lookupTimer);
    if (lookupWorthy(this.callsign)) this.#lookupTimer = setTimeout(() => void this.runLookup(), 700);
    this.scheduleCheck();
  }

  clearLookup(): void {
    clearTimeout(this.#lookupTimer);
    this.fromLog = [];
    this.countryFromCty = false;
    this.info = null;
    this.lookup = "idle";
    this.#filled = {};
    this.lookedUp = "";
  }

  /** Abandons the contact in progress: the callsign and its details, any reports typed for
   *  it, and a typed time. Band, frequency, mode and power stay, as they do after logging. */
  clear(): void {
    // WSJT-X can't be told to forget its DX call, so the form forgets it instead.
    const working = app.working?.toUpperCase();
    if (working && (this.fromWorking === working || this.callsign.trim().toUpperCase() === working)) {
      this.#ignoredWorking = working;
    }
    this.fromWorking = "";
    this.callsign = this.name = this.qth = this.grid = this.country = this.comment = "";
    this.rstSent = this.rstRcvd = defaultRst(this.mode);
    this.live = true;
    this.logged = null;
    this.problems = [];
    this.clearLookup();
    this.check = null;
    this.#checkFor = "";
    this.previous = [];
    this.previousFor = "";
    this.followRadio = true;
    this.focusTick++;
  }

  freqChanged(): void {
    const mhz = Number(this.freq);
    if (this.freq.trim() !== "" && Number.isFinite(mhz)) {
      const b = bandForFreq(mhz);
      if (b) this.band = b;
    }
  }

  changeMode(next: string): void {
    if (!this.editing && this.rstSent === defaultRst(this.mode)) this.rstSent = defaultRst(next);
    if (!this.editing && this.rstRcvd === defaultRst(this.mode)) this.rstRcvd = defaultRst(next);
    this.mode = next;
  }

  /** Something in the radio fields was changed by hand: stop following the radio. */
  byHand(): void {
    this.followRadio = false;
  }

  /** The QSO as the form has it, or the problems with it. */
  #qso(): { qso: QsoData; errors: string[] } {
    const errors: string[] = [];
    const number = (text: string, label: string): number | undefined => {
      if (text.trim() === "") return undefined;
      const n = Number(text);
      if (!Number.isFinite(n)) {
        errors.push(`${label} must be a number`);
        return undefined;
      }
      return n;
    };
    const nonEmpty = (text: string) => (text.trim() === "" ? undefined : text.trim());
    const qso: QsoData = {
      callsign: nonEmpty(this.callsign),
      qso_date: normaliseDate(this.date) ?? this.date,
      time_on: normaliseTime(this.time) ?? this.time,
      band: nonEmpty(this.band),
      freq: number(this.freq, "Frequency"),
      mode: this.mode,
      submode: nonEmpty(this.submode),
      rst_sent: nonEmpty(this.rstSent),
      rst_rcvd: nonEmpty(this.rstRcvd),
      tx_power: number(this.power, "Power"),
      name: nonEmpty(this.name),
      qth: nonEmpty(this.qth),
      grid: nonEmpty(this.grid),
      country: nonEmpty(this.country),
      comment: nonEmpty(this.comment),
      station_callsign: app.station?.callsign,
      my_gridsquare: app.station?.grid_square ?? undefined,
      created_by_client: "logbook",
    };
    // A new QSO records the equipment in use (an edit leaves what was logged).
    if (!this.editing) {
      const kit = qsoEquipment(app.equipment, this.band.trim());
      if (qso.tx_power === undefined && kit.power !== null) qso.tx_power = kit.power;
      const extra: Record<string, string> = {};
      if (kit.rig) extra.MY_RIG = kit.rig;
      if (kit.antenna) extra.MY_ANTENNA = kit.antenna;
      if (Object.keys(extra).length > 0) qso.extra_fields = extra;
    }
    return { qso, errors };
  }

  /** Logs the QSO (or saves the edit). True when it worked. */
  async submit(): Promise<boolean> {
    this.logged = null;
    if (this.wsOwned) {
      this.problems = [`${app.wsjtx?.program ?? "WSJT-X"} logs this QSO itself. Clear the form (Esc) to log another by hand.`];
      return false;
    }
    const { qso, errors } = this.#qso();
    if (errors.length > 0) {
      this.problems = errors;
      return false;
    }
    if (this.editing) return this.#saveChanges(this.editing, qso);
    this.busy = true;
    try {
      const saved = await app.api.createQso(qso);
      this.problems = [];
      this.logged = `Logged ${saved.callsign} on ${saved.band ?? saved.freq} ${saved.mode} at ${(saved.time_on ?? "").slice(0, 5)} UTC`;
      this.callsign = this.name = this.qth = this.grid = this.country = this.comment = "";
      this.clearLookup();
      this.check = null;
      this.#checkFor = "";
      this.previous = [];
      this.previousFor = "";
      this.followRadio = true;
      app.bumpLog();
      this.focusTick++;
      return true;
    } catch (e) {
      // The server reports every problem in one message, separated by "; ".
      this.problems = e instanceof ApiError ? e.message.split("; ") : [String(e)];
      return false;
    } finally {
      this.busy = false;
    }
  }

  /** Sends only what the operator changed, so fields the form doesn't show are left alone. */
  async #saveChanges(original: Qso, qso: QsoData): Promise<boolean> {
    const same = (a: unknown, b: unknown) => (a ?? null) === (b ?? null);
    const changes: Record<string, unknown> = {};
    for (const key of [
      "callsign", "qso_date", "band", "freq", "mode", "submode", "rst_sent", "rst_rcvd",
      "tx_power", "name", "qth", "grid", "country", "comment",
    ] as const) {
      if (!same(qso[key], original[key])) changes[key] = qso[key] ?? null;
    }
    // The form shows HH:MM; don't drop the seconds unless the time was changed.
    if (!same(qso.time_on, (original.time_on ?? "").slice(0, 5))) changes.time_on = qso.time_on;
    if (Object.keys(changes).length === 0) {
      this.problems = [];
      app.finishEdit();
      return true;
    }
    this.busy = true;
    try {
      await app.api.updateQso(original.id, changes);
      this.problems = [];
      app.bumpLog();
      app.finishEdit();
      return true;
    } catch (e) {
      this.problems = e instanceof ApiError ? e.message.split("; ") : [String(e)];
      return false;
    } finally {
      this.busy = false;
    }
  }
}

/** The new QSO being entered, shared by the operating panel and the New QSO screen. */
export const draft = new QsoDraft(true);
