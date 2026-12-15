<script lang="ts">
  import { onDestroy, untrack } from "svelte";
  import { COMMON_BANDS, COMMON_MODES, bandChoices, lookupWorthy, stationBands } from "@shacksuite/ui";
  import { app } from "./state.svelte";
  import { draft, QsoDraft } from "./qsoDraft.svelte";
  import StationCheckCard from "./StationCheckCard.svelte";
  import EquipmentPicker from "./EquipmentPicker.svelte";
  import { powerInUse } from "@shacksuite/ui";
  import WorkedBefore from "./WorkedBefore.svelte";

  // A new QSO is the shared draft (the operating panel shows the same one); a logged QSO
  // being changed gets a draft of its own.
  let editDraft = $state<QsoDraft | null>(null);
  $effect(() => {
    const qso = app.editing;
    untrack(() => {
      if (!qso) {
        editDraft = null;
        return;
      }
      const d = new QsoDraft(false);
      d.startEdit(qso);
      editDraft = d;
    });
  });
  const d = $derived(editDraft ?? draft);
  const editing = $derived(d.editing);
  /** WSJT-X is working the station in the form and logs the QSO: the form is for reading. */
  const ro = $derived(d.wsOwned);
  const program = $derived(app.wsjtx?.program ?? "WSJT-X");

  let callsignInput: HTMLInputElement | undefined = $state();
  $effect(() => {
    void d.focusTick;
    callsignInput?.focus();
  });

  // Leaving the screen without saving abandons the edit.
  onDestroy(() => {
    if (app.editing) app.editing = null;
  });

  function formKey(event: KeyboardEvent) {
    if (event.key === "Escape" && !editing && !(event.target instanceof HTMLSelectElement)) {
      event.preventDefault();
      d.clear();
    }
  }

  /** The bands in the station's slots grid, as the server gives them. */
  const ALL_SLOT_BANDS = ["160m", "80m", "60m", "40m", "30m", "20m", "17m", "15m", "12m", "10m", "6m"];
  const SLOT_BANDS = $derived(stationBands(app.bands, ALL_SLOT_BANDS, d.band));
  /** The band list: the station's bands, and the band already set (from the radio, say). */
  const BAND_LIST = $derived(bandChoices(app.bands, COMMON_BANDS, d.band));
  const FIELD_NAME = { name: "Name", qth: "QTH", grid: "Grid", country: "Country" } as const;

  let logButton: HTMLButtonElement | undefined = $state();
  /** Tab from the report received goes straight to Log: callsign, reports, log, and (once
   *  logged) back to the callsign, for running a pile-up from the keyboard. */
  function toLog(event: KeyboardEvent) {
    if (event.key === "Tab" && !event.shiftKey && logButton) {
      event.preventDefault();
      logButton.focus();
    }
  }

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    await d.submit();
  }
</script>

<section class="panel">
  <div class="panel-head"><h2>{editing ? `Edit QSO with ${editing.callsign}` : "New QSO"}</h2></div>

  <!-- Esc pressed in any of the form's fields clears it. The fields are the interactive
       elements; the form only hears their key presses. -->
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <form class="entry" onsubmit={submit} onkeydown={formKey}>
    <div class="entry-top" class:editing>
      {#if !editing}
        <!-- What the station would add: always here, so the form doesn't move as it fills. -->
        <div class="entry-station" aria-live="polite">
          {#if d.check}
            <StationCheckCard check={d.check} band={d.band} grid={d.grid} />
          {:else}
            <div class="station-check placeholder">
              <div class="check-head"><span class="check-country muted">Country, zones and distance</span></div>
              <table class="slots" aria-hidden="true">
                <thead><tr><th></th>{#each SLOT_BANDS as b (b)}<th class:here={b === d.band}>{b.replace("m", "")}</th>{/each}</tr></thead>
                <tbody>
                  {#each ["CW", "Ph", "Dig"] as row (row)}
                    <tr><th scope="row">{row}</th>{#each SLOT_BANDS as b (b)}<td class="slot" class:here={b === d.band}></td>{/each}</tr>
                  {/each}
                </tbody>
              </table>
              <p class="muted small">Type a callsign to see what it would add on each band and mode.</p>
            </div>
          {/if}
        </div>
      {/if}

      <fieldset class="entry-contact">
        <legend>Contact</legend>
        <!-- In the order Tab takes: callsign, the two reports, then Log (see contactKey). The
             other fields are placed around them by the grid. -->
        <label class="f-call">
          Callsign
          <input readonly={ro}
            class="mono callsign-input"
            bind:this={callsignInput}
            bind:value={d.callsign}
            oninput={() => d.callsignTyped()}
            onblur={() => void d.runLookup()}
            autocomplete="off"
            autocapitalize="characters"
            spellcheck="false"
            required
          />
        </label>
        <label class="f-sent">
          RST sent
          <input readonly={ro} class="mono rst" bind:value={d.rstSent} autocomplete="off" />
        </label>
        <label class="f-rcvd">
          RST received
          <input readonly={ro} class="mono rst" bind:value={d.rstRcvd} autocomplete="off" onkeydown={toLog} />
        </label>
        <label class="f-comment">
          Comment
          <input readonly={ro} bind:value={d.comment} autocomplete="off" />
        </label>
        <label class="f-name">
          Name
          <input readonly={ro} bind:value={d.name} autocomplete="off" class:from-log={d.fromLog.includes("name")} />
        </label>
        <label class="f-qth">
          QTH
          <input readonly={ro} bind:value={d.qth} autocomplete="off" class:from-log={d.fromLog.includes("qth")} />
        </label>
        <label class="f-grid">
          Grid
          <input readonly={ro} class="mono" bind:value={d.grid} autocomplete="off" spellcheck="false" placeholder="IO91wm" class:from-log={d.fromLog.includes("grid")} />
        </label>
        <label class="f-country">
          Country
          <input readonly={ro} bind:value={d.country} autocomplete="off" class:from-log={d.fromLog.includes("country") || d.countryFromCty} />
        </label>
        {#if !editing}
          <div class="f-source small" aria-live="polite">
            {#if d.lookup === "looking"}
              <span class="muted">Looking {d.callsign} up on QRZ…</span>
            {:else if d.lookup === "found" && d.info}
              <span class="muted">From QRZ.com{#if d.info.stale} (an older saved answer){/if}</span>
              <span>
                QSL:
                {[d.info.lotw && "LoTW", d.info.eqsl && "eQSL", d.info.paper_qsl && "direct"].filter(Boolean).join(", ") || "not stated"}{#if d.info.qsl_via}; via {d.info.qsl_via}{/if}
              </span>
              {#if d.info.iota}<span>IOTA {d.info.iota}</span>{/if}
              <button type="button" class="link" onclick={() => void d.runLookup(true)}>Refresh</button>
            {:else if d.lookup === "missing"}
              <span class="muted">QRZ has no record of {d.lookedUp}.</span>
            {:else if d.lookup === "off"}
              <span class="muted">
                QRZ isn't set up (<button type="button" class="link" onclick={() => (app.tab = "settings")}>Settings</button>).
              </span>
            {:else if d.lookup === "failed"}
              <span class="error-text">{d.lookupMessage}</span>
            {/if}
            {#if d.countryFromCty && !d.fromLog.includes("country")}
              <span class="from-log-note">Country from the country files</span>
            {/if}
            {#if d.fromLog.length}
              <span class="from-log-note">{d.fromLog.length === 4 ? "Details" : d.fromLog.map((f) => FIELD_NAME[f]).join(", ")} from your log</span>
            {/if}
          </div>
        {/if}
        {#if ro}
          <p class="f-note ws-strip" role="status">
            <span class="ws-tag">In {program}</span>
            <span class="muted">{program} logs this QSO itself, so the form is read-only: shown for its details. Clear (Esc) to log another by hand.</span>
          </p>
        {/if}
      </fieldset>
    </div>

    {#if !editing}
      <WorkedBefore
        call={lookupWorthy(d.callsign) ? d.callsign.trim().toUpperCase() : ""}
        contacts={d.previousFor === d.callsign.trim().toUpperCase() ? d.previous : []}
        loading={lookupWorthy(d.callsign) && d.previousFor !== d.callsign.trim().toUpperCase()}
        band={d.band}
        mode={d.mode}
      />
    {/if}

    <div class="entry-bottom">
    <fieldset class="entry-radio">
      <legend>
        Radio
        {#if !editing && app.rig?.link === "connected"}
          {#if d.radioLive}
            <span class="follow-note">following the radio</span>
          {:else}
            <button type="button" class="link follow-note" onclick={() => (d.followRadio = true)}>Follow the radio</button>
          {/if}
        {/if}
      </legend>
      <label>
        Band
        <select disabled={ro} bind:value={d.band} onchange={() => d.byHand()}>
          <option value="">(none)</option>
          {#each BAND_LIST as b (b)}
            <option value={b}>{b}</option>
          {/each}
        </select>
      </label>
      <label>
        Frequency (MHz)
        <input readonly={ro}
          class="mono"
          bind:value={d.freq}
          oninput={() => {
            d.byHand();
            d.freqChanged();
          }}
          inputmode="decimal"
          autocomplete="off"
          placeholder="14.074"
        />
      </label>
      <label>
        Mode
        <select disabled={ro}
          value={d.mode}
          onchange={(e) => {
            d.byHand();
            d.changeMode(e.currentTarget.value);
          }}
        >
          {#each COMMON_MODES as m (m)}
            <option value={m}>{m}</option>
          {/each}
        </select>
      </label>
      <label>
        Submode
        <input readonly={ro} bind:value={d.submode} oninput={() => d.byHand()} list="submodes" autocomplete="off" placeholder="USB" />
        <datalist id="submodes">
          <option value="USB"></option>
          <option value="LSB"></option>
        </datalist>
      </label>
      <label>
        Power (W)
        <input
          readonly={ro}
          class="mono"
          bind:value={d.power}
          inputmode="decimal"
          autocomplete="off"
          placeholder={editing ? "" : (powerInUse(app.equipment)?.toString() ?? "")}
          title={editing ? "" : "Leave empty for the power in use"}
        />
      </label>
      {#if !editing}
        <div class="wide">
          <EquipmentPicker band={d.band} disabled={ro} />
        </div>
      {/if}
    </fieldset>

    <fieldset class="entry-time">
      <legend>Time (UTC)</legend>
      <label>
        Date
        <input readonly={ro} class="mono" bind:value={d.date} oninput={() => (d.live = false)} placeholder="YYYY-MM-DD" />
      </label>
      <label>
        Time
        <input readonly={ro} class="mono" bind:value={d.time} oninput={() => (d.live = false)} placeholder="HH:MM" />
      </label>
      {#if !editing}
        <div class="live">
          <button type="button" onclick={() => (d.live = true)} disabled={d.live || ro}>
            {d.live ? "Following the clock" : "Use current time"}
          </button>
        </div>
      {/if}
    </fieldset>
    </div>

    <div class="actions">
      <button class="primary" type="submit" bind:this={logButton} disabled={d.busy || !app.connected || ro}>
        {#if editing}{d.busy ? "Saving…" : "Save changes"}{:else}{d.busy ? "Logging…" : "Log QSO"}{/if}
      </button>
      {#if editing}
        <button type="button" onclick={() => app.finishEdit()}>Cancel</button>
      {:else}
        <button type="button" onclick={() => d.clear()} title="Start afresh for the next QSO (Esc)">Clear</button>
      {/if}
      {#if !app.connected}
        <span class="muted">The server isn't reachable.</span>
      {/if}
    </div>

    <div class="messages" aria-live="polite">
      {#if d.logged}
        <p class="banner ok">{d.logged}</p>
      {/if}
      {#if d.problems.length > 0}
        <div class="banner error" role="alert">
          <strong>{editing ? "Couldn't save the changes:" : "Couldn't log this QSO:"}</strong>
          <ul>
            {#each d.problems as problem (problem)}
              <li>{problem}</li>
            {/each}
          </ul>
        </div>
      {/if}
    </div>
  </form>
</section>
