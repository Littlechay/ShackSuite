<script lang="ts">
  import {
    ApiError,
    COMMON_BANDS,
    COMMON_MODES,
    bandForFreq,
    defaultRst,
    normaliseDate,
    normaliseTime,
    utcDate,
    utcTime,
    type QsoData,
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

  function freqChanged() {
    const mhz = Number(freq);
    if (freq.trim() !== "" && Number.isFinite(mhz)) {
      const b = bandForFreq(mhz);
      if (b) band = b;
    }
  }

  function changeMode(next: string) {
    if (rstSent === defaultRst(mode)) rstSent = defaultRst(next);
    if (rstRcvd === defaultRst(mode)) rstRcvd = defaultRst(next);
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

    busy = true;
    try {
      const saved = await app.api.createQso(qso);
      problems = [];
      logged = `Logged ${saved.callsign} on ${saved.band ?? saved.freq} ${saved.mode} at ${(saved.time_on ?? "").slice(0, 5)} UTC`;
      callsign = name = qth = grid = country = comment = "";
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
  <div class="panel-head"><h2>New QSO</h2></div>

  <form class="entry" onsubmit={submit}>
    <fieldset>
      <legend>Contact</legend>
      <label class="wide">
        Callsign
        <input
          class="mono callsign-input"
          bind:this={callsignInput}
          bind:value={callsign}
          oninput={() => (callsign = callsign.toUpperCase())}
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
    </fieldset>

    <fieldset>
      <legend>Radio</legend>
      <label>
        Band
        <select bind:value={band}>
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
          oninput={freqChanged}
          inputmode="decimal"
          autocomplete="off"
          placeholder="14.074"
        />
      </label>
      <label>
        Mode
        <select value={mode} onchange={(e) => changeMode(e.currentTarget.value)}>
          {#each COMMON_MODES as m (m)}
            <option value={m}>{m}</option>
          {/each}
        </select>
      </label>
      <label>
        Submode
        <input bind:value={submode} list="submodes" autocomplete="off" placeholder="USB" />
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
      <div class="live">
        <button type="button" onclick={() => (live = true)} disabled={live}>
          {live ? "Following the clock" : "Use current time"}
        </button>
      </div>
    </fieldset>

    <div class="actions">
      <button class="primary" type="submit" disabled={busy || !app.connected}>
        {busy ? "Logging…" : "Log QSO"}
      </button>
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
          <strong>Couldn't log this QSO:</strong>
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
