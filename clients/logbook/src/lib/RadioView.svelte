<!--
  The radio: what it is doing (frequency, mode, meters, transmit), tuning it, band switching
  and its other controls (RigControls), push to talk, and the settings for reaching it through
  Hamlib's rigctld, including which Hamlib to use (HamlibPanel).
-->
<script lang="ts">
  import { untrack } from "svelte";
  import {
    formatFreq,
    formatOffset,
    rigMeter,
    parseFreq,
    rigModeChoices,
    rigOn,
    rigSetting,
    type RigModel,
    type RigSettings,
  } from "@shacksuite/ui";
  import HamlibPanel from "./HamlibPanel.svelte";
  import RigControls from "./RigControls.svelte";
  import { app } from "./state.svelte";
  import { keyName, ptt } from "./ptt.svelte";

  const rig = $derived(app.rig);
  const connected = $derived(rig?.link === "connected");

  // ------------------------------------------------------------------------------------------
  // Tuning

  let freqText = $state("");
  let tuning = $state(false);
  const typedHz = $derived(parseFreq(freqText));

  async function tune(event: SubmitEvent) {
    event.preventDefault();
    if (typedHz === null) return;
    tuning = true;
    if (await app.tune(typedHz)) freqText = "";
    tuning = false;
  }

  async function setMode(mode: string) {
    try {
      await app.api.setRigMode(mode);
    } catch (e) {
      app.showNotice(`Couldn't change the mode: ${e instanceof Error ? e.message : String(e)}`, 10, true);
    }
  }

  // ------------------------------------------------------------------------------------------
  // Settings

  let settings = $state<RigSettings | null>(null);
  let showSettings = $state(false);
  let saving = $state(false);
  let problem = $state<string | null>(null);
  let models = $state<RigModel[] | null>(null);
  let modelsProblem = $state<string | null>(null);
  let modelFilter = $state("");

  async function loadSettings() {
    const api = app.api;
    try {
      const s = await api.getRigSettings();
      if (api !== app.api) return;
      settings = s;
      if (!s.enabled) showSettings = true;
    } catch (e) {
      problem = e instanceof Error ? e.message : String(e);
    }
  }

  async function loadModels() {
    if (models || modelsProblem) return;
    try {
      models = await app.api.getRigModels();
    } catch (e) {
      modelsProblem = e instanceof Error ? e.message : String(e);
    }
  }

  $effect(() => {
    void app.serverUrl;
    if (app.connected) untrack(() => void loadSettings());
  });
  $effect(() => {
    if (showSettings && settings?.connection === "managed" && app.connected) untrack(() => void loadModels());
  });

  const shownModels = $derived.by(() => {
    if (!models) return [];
    const words = modelFilter.trim().toLowerCase().split(/\s+/).filter(Boolean);
    const list = models.filter((m) => {
      const text = `${m.number} ${m.maker} ${m.model}`.toLowerCase();
      return words.every((w) => text.includes(w));
    });
    // Keep the chosen model in the list whatever the filter says.
    const chosen = models.find((m) => m.number === settings?.model);
    return chosen && !list.includes(chosen) ? [chosen, ...list] : list;
  });

  async function save(event: SubmitEvent) {
    event.preventDefault();
    if (!settings) return;
    saving = true;
    problem = null;
    try {
      settings = await app.api.putRigSettings(settings);
      app.showNotice(settings.enabled ? "Radio settings saved: connecting." : "Radio settings saved: rig control is off.");
    } catch (e) {
      problem = e instanceof Error ? e.message : String(e);
    } finally {
      saving = false;
    }
  }

  /** After installing Hamlib: the server switched to it, so read the settings and models anew. */
  function hamlibInstalled() {
    models = null;
    modelsProblem = null;
    void loadSettings();
  }

  const modeChoices = $derived(rigModeChoices(rig?.features?.modes, rig?.rig_mode));
  const splitOn = $derived(rigOn(rig, "split") === true);
  const ritHz = $derived(rigOn(rig, "rit_on") === false ? 0 : (rigSetting(rig, "rit")?.value ?? 0));

  const BAUDS = [0, 1200, 2400, 4800, 9600, 19200, 38400, 57600, 115200];

  const linkText = $derived.by(() => {
    switch (rig?.link) {
      case "connected":
        return `Connected${rig.model_name ? ` to ${rig.model_name}` : ""}`;
      case "connecting":
        return "Connecting…";
      case "no_radio":
        return "rigctld is running, but the radio isn't answering";
      case "retrying":
        return "Not connected: trying again shortly";
      default:
        return "Rig control is off";
    }
  });

  // Always shown while connected, so the display keeps its size between receiving and
  // transmitting (see rigMeter).
  const meter = $derived(rig && connected ? rigMeter(rig, app.txSince ? (app.txNow - app.txSince) / 1000 : 0) : null);
</script>

<section class="panel radio-panel">
  <div class="panel-head">
    <h2>Radio</h2>
    <span class="status-line" class:error-text={rig?.link === "retrying" || rig?.link === "no_radio"}>{linkText}</span>
    <span class="grow"></span>
    <button onclick={() => (showSettings = !showSettings)} aria-expanded={showSettings}>Radio settings</button>
  </div>

  {#if !rig || rig.link === "off"}
    <p class="muted">
      Rig control is off. Fill in the <strong>Radio settings</strong> below and tick <em>Control the radio</em>: the
      Logbook will then show the radio's frequency and mode, tune it to spots, and key it.
      <button class="link help-link" onclick={() => app.openHelp("07-radio")}>How to set it up</button>
    </p>
  {:else}
    <div class="rig-display" class:tx={rig.ptt} class:stale={!connected}>
      <div class="rig-main">
        <div class="rig-freq mono" aria-label="Frequency">
          {rig.freq_hz ? formatFreq(rig.freq_hz) : "—.———.——"}<small>MHz</small>
        </div>
        <div class="rig-facts">
          {#if rig.band}<span>{rig.band}</span>{/if}
          {#if rig.rig_mode}<span class="mono">{rig.rig_mode}</span>{/if}
          {#if rig.passband_hz}<span>{(rig.passband_hz / 1000).toFixed(1)} kHz wide</span>{/if}
          {#if rig.vfo}<span>{rig.vfo}</span>{/if}
          {#if splitOn}<span class="rig-flag">Split</span>{/if}
          {#if ritHz !== 0}<span class="rig-flag mono">RIT {formatOffset(ritHz)}</span>{/if}
        </div>
      </div>
      <div class="rig-side">
        <span class="txrx" class:on={rig.ptt}>{rig.ptt ? "TX" : "RX"}</span>
        {#if meter}
          <div class="meter" role="meter" aria-valuemin={0} aria-valuemax={1} aria-valuenow={meter.fraction} aria-label={meter.title} title={meter.title}>
            <div class="meter-bar"><div class="meter-fill" class:tx={meter.tx} style:width="{meter.fraction * 100}%"></div></div>
            <span class="mono meter-label">{meter.label}</span>
          </div>
        {/if}
      </div>
    </div>

    {#if rig.message}
      <p class="rig-message" class:error-text={!connected || rig.message.startsWith("Transmit time-out")} aria-live="polite">
        {rig.message}
      </p>
    {/if}

    <div class="rig-controls">
      <form class="tune" onsubmit={tune}>
        <label>
          Frequency
          <input
            class="mono"
            bind:value={freqText}
            placeholder="14.074 or 14074"
            disabled={!connected}
            aria-invalid={freqText.trim() !== "" && typedHz === null}
          />
        </label>
        <button class="primary" disabled={!connected || typedHz === null || tuning}>Tune</button>
        {#if freqText.trim() && typedHz !== null}<span class="muted mono">{formatFreq(typedHz)}</span>{/if}
      </form>

      <label>
        Mode
        <select
          value={rig.rig_mode ?? ""}
          disabled={!connected}
          onchange={(e) => void setMode(e.currentTarget.value)}
        >
          {#each modeChoices as m (m.mode)}<option value={m.mode}>{m.label}</option>{/each}
        </select>
      </label>

      <button
        class="ptt-button"
        class:on={ptt.holding}
        disabled={!connected}
        onpointerdown={(e) => {
          e.currentTarget.setPointerCapture(e.pointerId);
          ptt.press();
        }}
        onpointerup={() => ptt.release()}
        onpointercancel={() => ptt.release()}
        onlostpointercapture={() => ptt.release()}
        title="Hold to transmit{ptt.enabled ? ` (or hold the ${keyName(ptt.code)} key)` : ''}"
      >
        {ptt.holding ? "Transmitting" : "Hold to transmit"}
      </button>
    </div>

    <RigControls />
  {/if}
</section>

<section class="panel">
  <div class="panel-head"><h2>Push to talk</h2></div>
  <div class="row-actions">
    <label class="check">
      <input type="checkbox" checked={ptt.enabled} onchange={(e) => ptt.setEnabled(e.currentTarget.checked)} />
      Hold a key to transmit, on any screen
    </label>
    <span>Key: <kbd>{keyName(ptt.code)}</kbd></span>
    <button onclick={() => (ptt.choosing = true)} disabled={!ptt.enabled}>
      {ptt.choosing ? "Press the key you want… (Esc to cancel)" : "Change key"}
    </button>
  </div>
  <p class="muted note">
    While the key is held the radio transmits; let go and it stops. Leaving the window stops it too. If the Logbook loses
    the server, the radio stops within three seconds, and no transmission lasts longer than
    {rig?.tx_timeout_s ?? 180} seconds. The key no longer types its character anywhere in the Logbook.
  </p>
</section>

{#if showSettings && settings}
  {@const s = settings}
  <section class="panel">
    <div class="panel-head"><h2>Radio settings</h2></div>
    <form class="rig-settings" onsubmit={save}>
      <label class="check">
        <input type="checkbox" bind:checked={s.enabled} /> Control the radio
      </label>

      <fieldset>
        <legend>How to reach the radio</legend>
        <label class="check">
          <input type="radio" name="connection" value="managed" bind:group={s.connection} />
          Start Hamlib's rigctld for me (usual)
        </label>
        <label class="check">
          <input type="radio" name="connection" value="external" bind:group={s.connection} />
          Use a rigctld that is already running
        </label>
      </fieldset>

      {#if s.connection === "managed"}
        <div class="model-picker">
          <label>
            Radio model
            <input bind:value={modelFilter} placeholder="Search: FT-857, K2, IC-7300…" autocomplete="off" />
          </label>
          {#if models}
            <select size="7" bind:value={s.model} aria-label="Radio model">
              {#each shownModels.slice(0, 400) as m (m.number)}
                <option value={m.number}>{m.maker} {m.model} ({m.number}){m.status === "Stable" ? "" : `, ${m.status}`}</option>
              {/each}
            </select>
          {:else if modelsProblem}
            <p class="error-text">{modelsProblem}</p>
            <label>Hamlib model number <input type="number" min="1" bind:value={s.model} /></label>
          {:else}
            <p class="muted">Asking rigctld for its list of models…</p>
          {/if}
        </div>
        <div class="grid-2">
          <label>
            Serial port
            <input bind:value={s.serial_port} placeholder="COM3" />
          </label>
          <label>
            Speed (baud)
            <select bind:value={s.baud}>
              {#each BAUDS as b (b)}<option value={b}>{b === 0 ? "The model's default" : b}</option>{/each}
            </select>
          </label>
          <label>
            rigctld
            <input bind:value={s.rigctld_path} placeholder="Found automatically" />
          </label>
          <label>
            Extra rigctld options
            <input bind:value={s.extra_args} placeholder="such as --set-conf=rts_state=OFF" />
          </label>
        </div>
        <HamlibPanel chosen={s.rigctld_path} onUse={(path) => (s.rigctld_path = path)} onInstalled={hamlibInstalled} />
      {/if}

      <div class="grid-2">
        <label>
          rigctld address
          <input bind:value={s.host} />
        </label>
        <label>
          rigctld port
          <input type="number" min="1" max="65535" bind:value={s.port} />
        </label>
        <label>
          Read the radio every (ms)
          <input type="number" min="250" max="5000" step="250" bind:value={s.poll_ms} />
        </label>
        <label>
          Longest transmission (s)
          <input type="number" min="10" max="600" bind:value={s.tx_timeout_s} />
        </label>
        <label>
          Mode for FT8 and other data when tuning to a spot
          <select bind:value={s.data_mode}>
            <option value="USB">USB (suits every radio)</option>
            <option value="PKTUSB">Data USB (PKTUSB), where the radio has it</option>
          </select>
        </label>
      </div>

      <p class="muted note">
        <strong>Sharing the radio with WS.</strong> Only one program can open the radio's serial port. With rigctld
        running, set WS (Settings, Radio) to <em>Rig: Hamlib NET rigctl</em> and <em>Network server:
        {s.host}:{s.port}</em>, with PTT method CAT. WS and the Logbook then share the radio.
        <button type="button" class="link help-link" onclick={() => app.openHelp("07-radio", "sharing-the-radio-with-ws")}>More</button>
      </p>

      {#if problem}<p class="error-text">{problem}</p>{/if}
      <div class="row-actions">
        <button class="primary" disabled={saving}>{saving ? "Saving…" : "Save"}</button>
      </div>
    </form>
  </section>
{/if}
