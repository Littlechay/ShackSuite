<script lang="ts">
  import EquipmentPicker from "./EquipmentPicker.svelte";
  // The operating panel: always in view beside (or above or below) whichever screen is open.
  // UTC and local time, the radio, a compact log form that shares its QSO with the New QSO
  // screen, and the callsign checked against the log. Clicking a spot, card or decode starts
  // a QSO here, so the list stays in view.
  import {
    bandForFreq,
    COMMON_BANDS,
    bandChoices,
    COMMON_MODES,
    formatFreq,
    rigMeter,
    sunParts,
    utcDate,
    utcTime,
    type StationCheck,
  } from "@shacksuite/ui";
  import { app } from "./state.svelte";
  import { draft as d } from "./qsoDraft.svelte";
  import StationCheckCard from "./StationCheckCard.svelte";

  /** `side`: a column beside the screens; `across`: a strip above or below them; `strip`:
   *  the whole of a narrow companion window; `bar`: the whole of a short log bar. */
  let { shape }: { shape: "side" | "across" | "strip" | "bar" } = $props();
  /** While WSJT-X works the station in the form, it logs the QSO: the form is for reading. */
  const ro = $derived(d.wsOwned);
  const program = $derived(app.wsjtx?.program ?? "WSJT-X");

  let now = $state(new Date());
  $effect(() => {
    const id = setInterval(() => (now = new Date()), 1000);
    return () => clearInterval(id);
  });

  const zone = Intl.DateTimeFormat().resolvedOptions().timeZone;
  const localTime = $derived(now.toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit", second: "2-digit", hour12: false }));
  const localDate = $derived(now.toLocaleDateString(undefined, { weekday: "short", day: "numeric", month: "short" }));
  const zoneName = $derived(
    now.toLocaleTimeString(undefined, { timeZoneName: "short" }).split(" ").slice(-1)[0] ?? zone,
  );
  const utcDay = $derived(now.toLocaleDateString(undefined, { weekday: "short", day: "numeric", month: "short", timeZone: "UTC" }));
  /** The local date differs from UTC's (the evening in New Zealand, say). */
  const otherDay = $derived(utcDate(now) !== now.toLocaleDateString("en-CA"));

  const sun = $derived(sunParts(app.solar));
  /** When NOAA's figures were fetched, and why the last fetch failed, for the tooltip. */
  const sunNote = $derived.by(() => {
    const s = app.solar;
    if (!s) return "";
    const at = s.fetched_at ? `Fetched ${utcTime(new Date(s.fetched_at)).slice(0, 5)} UTC from NOAA SWPC` : "From NOAA SWPC";
    return s.error ? `${at}. Some figures missing: ${s.error}` : at;
  });

  const rig = $derived(app.rig?.link === "connected" ? app.rig : null);
  // Always there while the radio is connected, so the panel never changes height: signal
  // strength receiving; power, SWR, ALC and the time transmitting.
  const meter = $derived(rig ? rigMeter(rig, app.txSince ? (app.txNow - app.txSince) / 1000 : 0) : null);
  /** WSJT-X's dial frequency, when there is no radio link. */
  const wsDial = $derived(!rig && app.wsjtx?.connected ? app.wsjtx.status : null);

  // With nothing typed, the station being worked in WSJT-X is checked instead, so its slots
  // and history are in view during the QSO.
  let workingCheck = $state<StationCheck | null>(null);
  /** What to check: WSJT-X's status arrives every few seconds, so only a change of station,
   *  band or mode (or of the log) asks again. */
  const workingKey = $derived.by(() => {
    const status = app.wsjtx?.status;
    const band = status ? (bandForFreq(status.dial_freq_hz / 1e6) ?? "") : "";
    return app.working ? [app.working, band, status?.mode ?? "", app.logVersion].join("|") : "";
  });
  $effect(() => {
    const [call, band, mode] = workingKey.split("|");
    if (!call) {
      workingCheck = null;
      return;
    }
    app.api
      .checkStation(call, band, mode)
      .then((c) => {
        if (app.working === call) workingCheck = c;
      })
      .catch(() => (workingCheck = null));
  });

  let callsignInput: HTMLInputElement | undefined = $state();
  let logButton: HTMLButtonElement | undefined = $state();
  /** Tab from the report received goes straight to Log: callsign, reports, log, callsign. */
  function toLog(event: KeyboardEvent) {
    if (event.key === "Tab" && !event.shiftKey && logButton) {
      event.preventDefault();
      logButton.focus();
    }
  }
  // Put the cursor in the callsign when a QSO is started from a list or after logging, unless
  // the New QSO screen (which has its own) is open.
  $effect(() => {
    void d.focusTick;
    if (app.tab !== "entry") callsignInput?.focus();
  });

  function formKey(event: KeyboardEvent) {
    if (event.key === "Escape" && !(event.target instanceof HTMLSelectElement)) {
      event.preventDefault();
      d.clear();
    }
  }

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    await d.submit();
  }
</script>

<aside class="ops-panel {shape === 'bar' ? 'in-bar' : shape === 'strip' ? 'in-strip' : shape}" aria-label="Operating panel">
  <section class="ops-clock" aria-label="Time">
    <div class="utc">
      <span class="mono big">{utcTime(now)}</span><span class="unit">UTC</span>
    </div>
    <div class="muted small">
      {utcDay} · local <span class="mono">{localTime.slice(0, 5)}</span> {zoneName}{otherDay ? ` ${localDate}` : ""}
    </div>
    {#if sun.length}
      <div class="ops-sun small" title={sunNote}>
        {#each sun as part, i (part.label)}
          {#if i > 0}<span class="sep" aria-hidden="true">·</span>{/if}
          <span class="sun-part" class:warn={part.warn} title={part.title}
            ><span class="muted">{part.label}</span>&nbsp;<span class="mono">{part.value}</span>{#if part.warn}<span class="visually-hidden">
                (disturbed)</span
              >{/if}</span
          >
        {/each}
      </div>
    {/if}
  </section>

  <section class="ops-radio" aria-label="Radio">
    {#if rig}
      <button class="ops-freq" class:tx={rig.ptt} onclick={() => (app.tab = "radio")} title="The radio: open the Radio screen">
        <span class="mono big">{rig.freq_hz ? formatFreq(rig.freq_hz) : "—"}</span>
        <span class="mode">{rig.rig_mode ?? ""}</span>
        {#if rig.band}<span class="muted">{rig.band}</span>{/if}
        <!-- Always there, hidden receiving, so the line keeps its width. -->
        <span class="tx-badge" class:off={!rig.ptt} aria-hidden={!rig.ptt}>TX</span>
      </button>
      {#if meter}
        <div class="ops-meter" class:tx={meter.tx} class:empty={!meter.reading} title={meter.title} role="meter" aria-label={meter.title} aria-valuemin={0} aria-valuemax={1} aria-valuenow={meter.fraction}>
          <div class="bar"><div class="fill" style="width: {Math.round(meter.fraction * 100)}%"></div></div>
          <span class="mono">{meter.label}</span>
        </div>
      {/if}
    {:else if wsDial}
      <div class="ops-freq passive" title="WSJT-X's dial frequency (no radio link here)">
        <span class="mono big">{formatFreq(wsDial.dial_freq_hz)}</span>
        <span class="mode">{wsDial.mode}</span>
        <span class="muted">{app.wsjtx?.program ?? "WSJT-X"}</span>
      </div>
    {:else}
      <button class="link muted" onclick={() => (app.tab = "radio")}>
        {app.rig && app.rig.link !== "off" ? (app.rig.message ?? "Radio not connected") : "No radio connected"}
      </button>
    {/if}
  </section>

  <!-- Esc in any field clears the QSO; Enter logs it. -->
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <form class="ops-form" class:ws-owned={ro} onsubmit={submit} onkeydown={formKey} aria-label="Log a QSO">
    {#if ro}
      <div class="ws-strip" role="status">
        <span class="ws-tag">In {program}</span>
        <span class="muted">{program} logs this QSO: shown for its details.</span>
      </div>
    {/if}
    <label class="call">
      <span class="visually-hidden">Callsign</span>
      <input
        class="mono callsign-input"
        bind:this={callsignInput}
        bind:value={d.callsign}
        oninput={() => d.callsignTyped()}
        onblur={() => void d.runLookup()}
        placeholder="Callsign"
        readonly={ro}
        autocomplete="off"
        autocapitalize="characters"
        spellcheck="false"
        required
      />
    </label>
    <label class="rst">
      <span>Sent</span>
      <input class="mono" bind:value={d.rstSent} autocomplete="off" readonly={ro} />
    </label>
    <label class="rst">
      <span>Rcvd</span>
      <input class="mono" bind:value={d.rstRcvd} autocomplete="off" onkeydown={toLog} readonly={ro} />
    </label>
    <label class="name">
      <span>Name</span>
      <input bind:value={d.name} autocomplete="off" readonly={ro} />
    </label>
    <label class="qth">
      <span>QTH</span>
      <input bind:value={d.qth} autocomplete="off" readonly={ro} />
    </label>
    <label class="grid">
      <span>Grid</span>
      <input class="mono" bind:value={d.grid} autocomplete="off" spellcheck="false" readonly={ro} />
    </label>
    <label class="comment">
      <span>Comment</span>
      <input bind:value={d.comment} autocomplete="off" readonly={ro} />
    </label>
    <div class="ops-conditions">
      <select
        bind:value={d.band}
        onchange={() => d.byHand()}
        disabled={ro}
        aria-label="Band"
        title={d.radioLive ? "Following the radio" : "Band"}
      >
        {#each bandChoices(app.bands, COMMON_BANDS, d.band) as b (b)}<option value={b}>{b}</option>{/each}
      </select>
      <input
        class="mono freq"
        bind:value={d.freq}
        oninput={() => {
          d.byHand();
          d.freqChanged();
        }}
        inputmode="decimal"
        readonly={ro}
        placeholder="MHz"
        aria-label="Frequency, MHz"
      />
      <select
        value={d.mode}
        onchange={(e) => {
          d.byHand();
          d.changeMode(e.currentTarget.value);
        }}
        disabled={ro}
        aria-label="Mode"
      >
        {#each COMMON_MODES as m (m)}<option value={m}>{m}</option>{/each}
      </select>
      <span class="mono time" title={d.live ? "Following the clock" : "Time typed on the New QSO screen"}>{d.time.slice(0, 5)}</span>
    </div>
    <div class="ops-equipment">
      <EquipmentPicker band={d.band} compact disabled={ro} />
    </div>
    <div class="ops-actions">
      {#if ro}
        <button type="button" onclick={() => d.clear()} title="Let {program} carry on, and clear the form for a QSO by hand (Esc)">Clear</button>
      {:else}
        <button class="primary" type="submit" bind:this={logButton} disabled={d.busy || !app.connected}>{d.busy ? "Logging…" : "Log"}</button>
        <button type="button" onclick={() => d.clear()} title="Start afresh (Esc)">Clear</button>
      {/if}
      <button type="button" class="link" onclick={() => (app.tab = "entry")} title="The full form: power, submode, date and time">
        More fields
      </button>
      {#if app.rig?.link === "connected" || app.wsjtx?.connected}
        {#if d.radioLive}
          <span class="muted follow">following the radio</span>
        {:else if d.wsjtxLive}
          <span class="muted follow">following {app.wsjtx?.program ?? "WSJT-X"}</span>
        {:else}
          <button type="button" class="link follow" onclick={() => (d.followRadio = true)}>
            Follow the {app.rig?.link === "connected" ? "radio" : (app.wsjtx?.program ?? "WSJT-X")}
          </button>
        {/if}
      {/if}
    </div>
    <div class="ops-messages" aria-live="polite">
      {#if d.logged}<p class="ok-text small">{d.logged}</p>{/if}
      {#if d.problems.length > 0}
        <p class="error-text small" role="alert">{d.problems.join("; ")}</p>
      {/if}
    </div>
  </form>

  <section class="ops-check" aria-label="The station against the log" aria-live="polite">
    {#if d.check}
      <StationCheckCard check={d.check} band={d.band} grid={d.grid} compact />
      {#if d.info && d.lookup === "found"}
        <p class="muted small qrz-line">
          {[d.info.name, d.info.qth, d.info.state].filter(Boolean).join(", ")}
          {#if d.info.lotw}· LoTW{/if}{#if d.info.qsl_via}· via {d.info.qsl_via}{/if}
        </p>
      {/if}
    {:else if d.lookup === "looking"}
      <p class="muted small">Looking {d.callsign} up…</p>
    {:else if !d.callsign && workingCheck}
      <p class="muted small working-label">Working <strong class="mono">{workingCheck.call}</strong> in {app.wsjtx?.program ?? "WSJT-X"}</p>
      <StationCheckCard
        check={workingCheck}
        grid={app.wsjtx?.status?.dx_grid ?? ""}
        band={app.wsjtx?.status ? (bandForFreq(app.wsjtx.status.dial_freq_hz / 1e6) ?? "") : ""}
        compact
      />
    {:else}
      <p class="muted small hint">
        Type a callsign, or click a spot, card or decode, to see what it would add and when you last worked it.
      </p>
    {/if}
  </section>
</aside>
