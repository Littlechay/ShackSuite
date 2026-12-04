<script lang="ts">
  import { onDestroy, untrack } from "svelte";
  import {
    ApiError,
    COMMON_BANDS,
    applyLookup,
    lookupWorthy,
    type CallsignInfo,
    type ContactFields,
    COMMON_MODES,
    bandForFreq,
    defaultRst,
    normaliseDate,
    normaliseTime,
    utcDate,
    utcTime,
    type Qso,
    type QsoData,
    logModeFor,
  } from "@shacksuite/ui";
  import { app } from "./state.svelte";

  // Contact details, cleared after each QSO.
  let callsign = $state("");
  let name = $state("");
  let qth = $state("");
  let grid = $state("");
  let country = $state("");
  let comment = $state("");

  // Operating conditions, kept between QSOs.
  let band = $state("20m");
  let freq = $state("");
  let mode = $state("SSB");
  let submode = $state("");
  let rstSent = $state("59");
  let rstRcvd = $state("59");
  let power = $state("");

  // Time: follows the clock until the operator types a value.
  let live = $state(true);
  let date = $state(utcDate());
  let time = $state(utcTime());

  let problems = $state<string[]>([]);
  let logged = $state<string | null>(null);
  let busy = $state(false);
  let callsignInput: HTMLInputElement | undefined = $state();

  // Callsign lookup (QRZ.com, through the server).
  /** What the latest lookup found, for the card beside the form. */
  let info = $state<CallsignInfo | null>(null);
  /** idle, looking, found, missing (not on QRZ), off (not set up) or failed. */
  let lookup = $state<"idle" | "looking" | "found" | "missing" | "off" | "failed">("idle");
  let lookupMessage = $state("");
  /** What the last lookup put in the form, so a later one can replace it but not typing. */
  let filled: Partial<ContactFields> = {};
  /** The callsign the last lookup was for, so it isn't repeated. */
  let lookedUp = $state("");
  let lookupTimer: ReturnType<typeof setTimeout> | undefined;

  async function runLookup(refresh = false) {
    clearTimeout(lookupTimer);
    const call = callsign.trim().toUpperCase();
    if (editing || !lookupWorthy(call) || (call === lookedUp && !refresh)) return;
    lookedUp = call;
    lookup = "looking";
    let found: CallsignInfo | null = null;
    try {
      found = await app.api.lookupCallsign(call, refresh);
      lookup = "found";
    } catch (e) {
      const status = e instanceof ApiError ? e.status : 0;
      lookup = status === 404 ? "missing" : status === 409 ? "off" : "failed";
      lookupMessage = e instanceof Error ? e.message : String(e);
    }
    // Typing moved on while QRZ was answering: this answer is for an older callsign.
    if (callsign.trim().toUpperCase() !== call) return;
    info = found;
    const result = applyLookup({ name, qth, grid, country }, filled, found);
    ({ name, qth, grid, country } = result.fields);
    filled = result.filled;
  }

  /** Looks the callsign up once typing pauses. */
  function callsignTyped() {
    callsign = callsign.toUpperCase();
    clearTimeout(lookupTimer);
    if (lookupWorthy(callsign)) lookupTimer = setTimeout(() => void runLookup(), 700);
  }

  function clearLookup() {
    clearTimeout(lookupTimer);
    info = null;
    lookup = "idle";
    filled = {};
    lookedUp = "";
  }
  /** The QSO being changed, when editing rather than logging a new one. */
  let editing = $state<Qso | null>(null);

  // Arriving from the log: show the QSO to change.
  $effect(() => {
    const qso = app.editing;
    if (!qso) return;
    untrack(() => {
      editing = qso;
      callsign = qso.callsign ?? "";
      name = qso.name ?? "";
      qth = qso.qth ?? "";
      grid = qso.grid ?? "";
      country = qso.country ?? "";
      comment = qso.comment ?? "";
      band = qso.band ?? "";
      freq = qso.freq?.toString() ?? "";
      mode = qso.mode ?? "SSB";
      submode = qso.submode ?? "";
      rstSent = qso.rst_sent ?? "";
      rstRcvd = qso.rst_rcvd ?? "";
      power = qso.tx_power?.toString() ?? "";
      date = qso.qso_date ?? "";
      time = (qso.time_on ?? "").slice(0, 5);
      live = false;
      logged = null;
      problems = [];
    });
  });

  // Leaving the screen without saving abandons the edit.
  onDestroy(() => {
    if (app.editing) app.editing = null;
    clearTimeout(lookupTimer);
  });

  $effect(() => {
    if (!live) return;
    const tick = () => {
      const now = new Date();
      date = utcDate(now);
      time = utcTime(now);
    };
    tick();
    const id = setInterval(tick, 1000);
    return () => clearInterval(id);
  });

  // Following the radio: while it is connected, band, frequency and mode come from it, until
  // one of them is changed by hand. Clear, or logging a QSO, starts following again. A data
  // mode on the radio (PKTUSB) can't say which mode (FT8, RTTY…), so the log mode is kept.
  let followRadio = $state(true);
  const radioLive = $derived(
    !editing && followRadio && app.rig?.link === "connected" && !!app.rig.freq_hz,
  );
  $effect(() => {
    if (!radioLive) return;
    const hz = app.rig?.freq_hz;
    const rigMode = app.rig?.rig_mode;
    const rigBand = app.rig?.band;
    untrack(() => {
      if (!hz) return;
      freq = (hz / 1e6).toFixed(6).replace(/0+$/, "").replace(/\.$/, "");
      const b = rigBand ?? bandForFreq(hz / 1e6);
      if (b) band = b;
      const fromRadio = logModeFor(rigMode);
      if (fromRadio) {
        if (mode !== fromRadio.mode) changeMode(fromRadio.mode);
        submode = fromRadio.submode ?? "";
      }
    });
  });

  /** Something in the radio fields was changed by hand: stop following the radio. */
  function byHand() {
    followRadio = false;
  }

  // Arriving from the DX cluster: start a QSO with the spotted station.
  $effect(() => {
    const spotted = app.prefill;
    if (!spotted) return;
    untrack(() => {
      callsign = spotted.callsign;
      name = qth = country = comment = "";
      grid = spotted.grid ?? "";
      freq = spotted.freq;
      if (spotted.band) band = spotted.band;
      if (spotted.mode && COMMON_MODES.includes(spotted.mode)) changeMode(spotted.mode);
      submode = spotted.submode ?? "";
      live = true;
      logged = null;
      problems = [];
      clearLookup();
      filled = spotted.grid ? { grid: spotted.grid } : {};
      void runLookup();
      // The spot's frequency and mode stand, whatever the radio says.
      followRadio = false;
    });
    app.prefill = null;
    callsignInput?.focus();
  });

  /** Abandons the contact in progress: the callsign and its details, any reports typed for
   *  it, and a typed time. Band, frequency, mode and power stay, as they do after logging. */
  function clearForm() {
    callsign = name = qth = grid = country = comment = "";
    rstSent = rstRcvd = defaultRst(mode);
    live = true;
    logged = null;
    problems = [];
    clearLookup();
    followRadio = true;
    callsignInput?.focus();
  }

  function formKey(event: KeyboardEvent) {
    if (event.key === "Escape" && !editing && !(event.target instanceof HTMLSelectElement)) {
      event.preventDefault();
      clearForm();
    }
  }

  function freqChanged() {
    const mhz = Number(freq);
    if (freq.trim() !== "" && Number.isFinite(mhz)) {
      const b = bandForFreq(mhz);
      if (b) band = b;
    }
  }

  function changeMode(next: string) {
    if (!editing && rstSent === defaultRst(mode)) rstSent = defaultRst(next);
    if (!editing && rstRcvd === defaultRst(mode)) rstRcvd = defaultRst(next);
    mode = next;
  }

  function number(text: string, label: string, errors: string[]): number | undefined {
    if (text.trim() === "") return undefined;
    const n = Number(text);
    if (!Number.isFinite(n)) {
      errors.push(`${label} must be a number`);
      return undefined;
    }
    return n;
  }

  function nonEmpty(text: string): string | undefined {
    const t = text.trim();
    return t === "" ? undefined : t;
  }

  /** Sends only what the operator changed, so fields the form doesn't show are left alone. */
  async function saveChanges(original: Qso, qso: QsoData) {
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
      problems = [];
      app.finishEdit();
      return;
    }
    busy = true;
    try {
      await app.api.updateQso(original.id, changes);
      problems = [];
      app.bumpLog();
      app.finishEdit();
    } catch (e) {
      problems = e instanceof ApiError ? e.message.split("; ") : [String(e)];
    } finally {
      busy = false;
    }
  }

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    logged = null;
    const errors: string[] = [];

    const qso: QsoData = {
      callsign: nonEmpty(callsign),
      qso_date: normaliseDate(date) ?? date,
      time_on: normaliseTime(time) ?? time,
      band: nonEmpty(band),
      freq: number(freq, "Frequency", errors),
      mode,
      submode: nonEmpty(submode),
      rst_sent: nonEmpty(rstSent),
      rst_rcvd: nonEmpty(rstRcvd),
      tx_power: number(power, "Power", errors),
      name: nonEmpty(name),
      qth: nonEmpty(qth),
      grid: nonEmpty(grid),
      country: nonEmpty(country),
      comment: nonEmpty(comment),
      station_callsign: app.station?.callsign,
      my_gridsquare: app.station?.grid_square ?? undefined,
      created_by_client: "logbook",
    };
    if (errors.length > 0) {
      problems = errors;
      return;
    }

    if (editing) {
      await saveChanges(editing, qso);
      return;
    }

    busy = true;
    try {
      const saved = await app.api.createQso(qso);
      problems = [];
      logged = `Logged ${saved.callsign} on ${saved.band ?? saved.freq} ${saved.mode} at ${(saved.time_on ?? "").slice(0, 5)} UTC`;
      callsign = name = qth = grid = country = comment = "";
      clearLookup();
      followRadio = true;
      app.bumpLog();
      callsignInput?.focus();
    } catch (e) {
      // The server reports every problem in one message, separated by "; ".
      problems = e instanceof ApiError ? e.message.split("; ") : [String(e)];
    } finally {
      busy = false;
    }
  }
</script>

<section class="panel">
  <div class="panel-head"><h2>{editing ? `Edit QSO with ${editing.callsign}` : "New QSO"}</h2></div>

  <!-- Esc pressed in any of the form's fields clears it. The fields are the interactive
       elements; the form only hears their key presses. -->
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <form class="entry" onsubmit={submit} onkeydown={formKey}>
    <fieldset>
      <legend>Contact</legend>
      <label class="wide">
        Callsign
        <input
          class="mono callsign-input"
          bind:this={callsignInput}
          bind:value={callsign}
          oninput={callsignTyped}
          onblur={() => void runLookup()}
          autocomplete="off"
          autocapitalize="characters"
          spellcheck="false"
          required
        />
      </label>
      <label>
        Name
        <input bind:value={name} autocomplete="off" />
      </label>
      <label>
        QTH
        <input bind:value={qth} autocomplete="off" />
      </label>
      <label>
        Grid
        <input class="mono" bind:value={grid} autocomplete="off" spellcheck="false" placeholder="IO91wm" />
      </label>
      <label>
        Country
        <input bind:value={country} autocomplete="off" />
      </label>
      <label class="wide">
        Comment
        <input bind:value={comment} autocomplete="off" />
      </label>
      {#if !editing && lookup !== "idle"}
        <div class="lookup-card" aria-live="polite">
          {#if lookup === "looking"}
            <span class="muted">Looking {callsign} up on QRZ…</span>
          {:else if lookup === "found" && info}
            <div class="lookup-head">
              <strong class="mono">{info.callsign}</strong>
              {#if info.name}<span>{info.name}</span>{/if}
              <span class="muted">
                {[info.qth, info.state, info.country].filter(Boolean).join(", ")}
              </span>
            </div>
            <div class="lookup-details">
              {#if info.grid}<span>Grid <span class="mono">{info.grid}</span></span>{/if}
              {#if info.cq_zone}<span>CQ {info.cq_zone}</span>{/if}
              {#if info.itu_zone}<span>ITU {info.itu_zone}</span>{/if}
              {#if info.iota}<span>IOTA {info.iota}</span>{/if}
              <span>
                QSL:
                {[info.lotw && "LoTW", info.eqsl && "eQSL", info.paper_qsl && "direct"].filter(Boolean).join(", ") || "not stated"}{#if info.qsl_via}; via {info.qsl_via}{/if}
              </span>
              <span class="muted">
                From QRZ.com{#if info.stale}, an older saved answer: QRZ couldn't be reached{/if}
              </span>
              <button type="button" class="link" onclick={() => void runLookup(true)}>Refresh</button>
            </div>
          {:else if lookup === "missing"}
            <span class="muted">QRZ has no record of {lookedUp}.</span>
          {:else if lookup === "off"}
            <span class="muted">
              Set up QRZ in <button type="button" class="link" onclick={() => (app.tab = "settings")}>Settings</button>
              to fill in name, QTH and grid as you type a callsign.
            </span>
          {:else if lookup === "failed"}
            <span class="error-text">{lookupMessage}</span>
          {/if}
        </div>
      {/if}
    </fieldset>

    <fieldset>
      <legend>
        Radio
        {#if !editing && app.rig?.link === "connected"}
          {#if radioLive}
            <span class="follow-note">following the radio</span>
          {:else}
            <button type="button" class="link follow-note" onclick={() => (followRadio = true)}>Follow the radio</button>
          {/if}
        {/if}
      </legend>
      <label>
        Band
        <select bind:value={band} onchange={byHand}>
          <option value="">(none)</option>
          {#if band && !COMMON_BANDS.includes(band)}
            <option value={band}>{band}</option>
          {/if}
          {#each COMMON_BANDS as b (b)}
            <option value={b}>{b}</option>
          {/each}
        </select>
      </label>
      <label>
        Frequency (MHz)
        <input
          class="mono"
          bind:value={freq}
          oninput={() => {
            byHand();
            freqChanged();
          }}
          inputmode="decimal"
          autocomplete="off"
          placeholder="14.074"
        />
      </label>
      <label>
        Mode
        <select
          value={mode}
          onchange={(e) => {
            byHand();
            changeMode(e.currentTarget.value);
          }}
        >
          {#each COMMON_MODES as m (m)}
            <option value={m}>{m}</option>
          {/each}
        </select>
      </label>
      <label>
        Submode
        <input bind:value={submode} oninput={byHand} list="submodes" autocomplete="off" placeholder="USB" />
        <datalist id="submodes">
          <option value="USB"></option>
          <option value="LSB"></option>
        </datalist>
      </label>
      <label>
        RST sent
        <input class="mono" bind:value={rstSent} autocomplete="off" />
      </label>
      <label>
        RST received
        <input class="mono" bind:value={rstRcvd} autocomplete="off" />
      </label>
      <label>
        Power (W)
        <input class="mono" bind:value={power} inputmode="decimal" autocomplete="off" />
      </label>
    </fieldset>

    <fieldset>
      <legend>Time (UTC)</legend>
      <label>
        Date
        <input class="mono" bind:value={date} oninput={() => (live = false)} placeholder="YYYY-MM-DD" />
      </label>
      <label>
        Time
        <input class="mono" bind:value={time} oninput={() => (live = false)} placeholder="HH:MM" />
      </label>
      {#if !editing}
        <div class="live">
          <button type="button" onclick={() => (live = true)} disabled={live}>
            {live ? "Following the clock" : "Use current time"}
          </button>
        </div>
      {/if}
    </fieldset>

    <div class="actions">
      <button class="primary" type="submit" disabled={busy || !app.connected}>
        {#if editing}{busy ? "Saving…" : "Save changes"}{:else}{busy ? "Logging…" : "Log QSO"}{/if}
      </button>
      {#if editing}
        <button type="button" onclick={() => app.finishEdit()}>Cancel</button>
      {:else}
        <button type="button" onclick={clearForm} title="Start afresh for the next QSO (Esc)">Clear</button>
      {/if}
      {#if !app.connected}
        <span class="muted">The server isn't reachable.</span>
      {/if}
    </div>

    <div class="messages" aria-live="polite">
      {#if logged}
        <p class="banner ok">{logged}</p>
      {/if}
      {#if problems.length > 0}
        <div class="banner error" role="alert">
          <strong>{editing ? "Couldn't save the changes:" : "Couldn't log this QSO:"}</strong>
          <ul>
            {#each problems as problem (problem)}
              <li>{problem}</li>
            {/each}
          </ul>
        </div>
      {/if}
    </div>
  </form>
</section>
