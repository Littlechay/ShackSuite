<script lang="ts">
  import { untrack } from "svelte";
  import { ApiError, DEFAULT_SERVER_URL, HF_BANDS, VHF_BANDS, type StationSettingsInput } from "@shacksuite/ui";
  import { formatLongitude } from "@shacksuite/ui";
  import { locatorHere, position } from "./position.svelte";
  import { app } from "./state.svelte";
  import { mapPrefs } from "./map/prefs.svelte";
  import { theme, type ThemeChoice } from "./theme.svelte";
  import QrzSettingsPanel from "./QrzSettingsPanel.svelte";
  import QrzJobsPanel from "./QrzJobsPanel.svelte";
  import LotwPanel from "./LotwPanel.svelte";
  import EqslPanel from "./EqslPanel.svelte";
  import ClublogPanel from "./ClublogPanel.svelte";
  import PskReporterPanel from "./PskReporterPanel.svelte";
  import AwardsPanel from "./AwardsPanel.svelte";
  import { SOUNDS, alertPrefs, playSound } from "./alerts.svelte";
  import WatchlistPanel from "./WatchlistPanel.svelte";
  import { layout, PANEL_PLACES, type PanelPlace } from "./layoutPrefs.svelte";

  const PLACE_LABEL: Record<PanelPlace, string> = {
    auto: "Automatic",
    right: "Right",
    left: "Left",
    top: "Above",
    bottom: "Below",
  };

  const THEMES: { id: ThemeChoice; label: string }[] = [
    { id: "system", label: "System" },
    { id: "light", label: "Light" },
    { id: "dark", label: "Dark" },
  ];

  let fixedLon = $state(mapPrefs.centre.kind === "longitude" ? String(mapPrefs.centre.lon) : "");
  const lonProblem = $derived.by(() => {
    if (mapPrefs.centre.kind !== "longitude") return null;
    const n = Number(fixedLon);
    return fixedLon.trim() === "" || !Number.isFinite(n) || n < -180 || n > 180
      ? "Enter a longitude from -180 (west) to 180 (east)"
      : null;
  });

  function useFixedLongitude(text: string) {
    fixedLon = text;
    const n = Number(text);
    if (text.trim() !== "" && Number.isFinite(n) && n >= -180 && n <= 180) {
      mapPrefs.setCentre({ kind: "longitude", lon: n });
    }
  }

  let url = $state(app.serverUrl);

  let callsign = $state("");
  let gridSquare = $state("");
  let qth = $state("");
  let country = $state("");
  let dxcc = $state("");
  let timezone = $state("");
  let stationName = $state("");
  let bands = $state<string[]>([]);
  let dirty = $state(false);
  let problems = $state<string[]>([]);
  let saved = $state(false);
  let busy = $state(false);

  // Fill the form from the server's settings, unless the user has started editing.
  $effect(() => {
    const s = app.station;
    untrack(() => {
      if (dirty) return;
      callsign = s?.callsign ?? "";
      gridSquare = s?.grid_square ?? "";
      qth = s?.qth ?? "";
      country = s?.country ?? "";
      dxcc = s?.dxcc?.toString() ?? "";
      timezone = s?.timezone ?? "";
      stationName = s?.station_name ?? "";
      bands = [...(s?.bands ?? [])];
    });
  });

  let locating = $state(false);
  let hereNote = $state("");
  /** Fills the grid square from this computer's position (save to keep it). */
  async function useHere() {
    locating = true;
    hereNote = "";
    try {
      gridSquare = await locatorHere();
      edited();
      hereNote = `This computer is in ${gridSquare}. Save to use it.`;
    } catch (e) {
      hereNote = `Couldn't find the position: ${e instanceof Error ? e.message : String(e)}`;
    } finally {
      locating = false;
    }
  }

  function edited() {
    dirty = true;
    saved = false;
  }

  function toggleBand(band: string) {
    bands = bands.includes(band) ? bands.filter((b) => b !== band) : [...bands, band];
    edited();
  }

  const BAND_GROUPS = [
    { label: "LF to HF", bands: HF_BANDS },
    { label: "VHF and up", bands: VHF_BANDS },
  ];

  function opt(text: string): string | null {
    const t = text.trim();
    return t === "" ? null : t;
  }

  async function save(event: SubmitEvent) {
    event.preventDefault();
    const dxccNumber = dxcc.trim() === "" ? null : Number(dxcc);
    if (dxccNumber !== null && !Number.isInteger(dxccNumber)) {
      problems = ["DXCC must be a whole number"];
      return;
    }
    const input: StationSettingsInput = {
      callsign,
      grid_square: opt(gridSquare),
      qth: opt(qth),
      country: opt(country),
      dxcc: dxccNumber,
      timezone: opt(timezone),
      station_name: opt(stationName),
      bands,
    };
    busy = true;
    try {
      app.station = await app.api.putStation(input);
      dirty = false;
      problems = [];
      saved = true;
    } catch (e) {
      saved = false;
      problems = e instanceof ApiError ? e.message.split("; ") : [String(e)];
    } finally {
      busy = false;
    }
  }
</script>

<section class="panel">
  <div class="panel-head"><h2>Server</h2></div>
  <form
    class="inline-form"
    onsubmit={(e) => {
      e.preventDefault();
      app.setServerUrl(url);
      url = app.serverUrl;
    }}
  >
    <label class="grow">
      Shack Server address
      <input class="mono" bind:value={url} spellcheck="false" autocomplete="off" />
    </label>
    <button type="submit">Save and test</button>
    <button type="button" onclick={() => (url = DEFAULT_SERVER_URL)}>Reset</button>
  </form>
  <p class="muted">
    {#if app.connection.state === "ok"}
      Connected to server {app.connection.health.server_version} (API {app.connection.health.api_version}).
    {:else if app.connection.state === "down"}
      {app.connection.message}
    {:else}
      Connecting…
    {/if}
  </p>
</section>

<section class="panel">
  <div class="panel-head"><h2>Station</h2></div>
  {#if !app.station && app.connected}
    <p class="banner warn">Station settings haven't been set yet. Enter your callsign to get started.</p>
  {/if}
  <form class="entry" onsubmit={save}>
    <fieldset>
      <legend>Your station</legend>
      <label>
        Callsign
        <input class="mono" bind:value={callsign} oninput={() => { callsign = callsign.toUpperCase(); edited(); }} required />
      </label>
      <label>
        Grid square
        <input class="mono" bind:value={gridSquare} oninput={edited} placeholder="IO91wm" disabled={position.following} />
      </label>
      <div class="wide where-now">
        <button type="button" onclick={useHere} disabled={locating || position.following}>
          {locating ? "Finding…" : "Use this computer's position"}
        </button>
        <label class="check">
          <input
            type="checkbox"
            checked={position.following}
            onchange={(e) => position.setFollowing(e.currentTarget.checked)}
          />
          Keep it up to date (portable, mobile, maritime mobile)
        </label>
        {#if position.note || hereNote}<span class="muted small">{position.note || hereNote}</span>{/if}
      </div>
      <label>
        QTH
        <input bind:value={qth} oninput={edited} />
      </label>
      <label>
        Country
        <input bind:value={country} oninput={edited} />
      </label>
      <label>
        DXCC entity number
        <input class="mono" bind:value={dxcc} oninput={edited} inputmode="numeric" />
      </label>
      <label>
        Time zone
        <input bind:value={timezone} oninput={edited} placeholder="Pacific/Auckland" />
      </label>
      <label>
        Station name
        <input bind:value={stationName} oninput={edited} />
      </label>
    </fieldset>
    <fieldset class="station-bands">
      <legend>Bands you work</legend>
      <p class="muted small wide">
        Band lists, filters and charts show only these. Choose none to show every band. QSOs on other bands
        stay in the log and can still be found with <span class="mono">band:160m</span> in the log's search.
      </p>
      {#each BAND_GROUPS as group (group.label)}
        <div class="band-group wide" role="group" aria-label={group.label}>
          <span class="muted small">{group.label}</span>
          {#each group.bands as b (b)}
            <button
              type="button"
              class="chip"
              class:on={bands.includes(b)}
              aria-pressed={bands.includes(b)}
              onclick={() => toggleBand(b)}>{b}</button
            >
          {/each}
        </div>
      {/each}
      <div class="wide">
        <button type="button" class="link" onclick={() => { bands = []; edited(); }} disabled={bands.length === 0}
          >Show every band</button
        >
      </div>
    </fieldset>
    <div class="actions">
      <button class="primary" type="submit" disabled={busy || !app.connected}>Save station settings</button>
      {#if saved}<span class="ok-text">Saved.</span>{/if}
    </div>
    {#if problems.length > 0}
      <div class="banner error" role="alert">
        <ul>
          {#each problems as problem (problem)}<li>{problem}</li>{/each}
        </ul>
      </div>
    {/if}
  </form>
</section>

<QrzSettingsPanel />

<QrzJobsPanel />

<LotwPanel />
<EqslPanel />
<ClublogPanel />

<PskReporterPanel />

<AwardsPanel />

<section class="panel">
  <div class="panel-head"><h2>Alerts</h2></div>
  <p class="muted note">
    When a station calls you in WSJT-X or WS, a band across the top of every screen says so, with a button to answer,
    and the station gets a pulsing ring on the map. These sounds can go with that, and with stations worth knowing
    about. Each station sounds at most once per band every 15 minutes. The choices are kept on this computer.
    <button class="link help-link" onclick={() => app.openHelp("09-settings", "alerts")}>More on alerts</button>
  </p>
  <table class="sounds">
    <thead><tr><th>Sound when</th><th>On</th><th>Volume</th><th></th></tr></thead>
    <tbody>
      {#each SOUNDS as s (s.id)}
        {@const set = alertPrefs.sounds[s.id]}
        <tr>
          <td>{s.label} <span class="muted">({s.when})</span></td>
          <td>
            <input
              type="checkbox"
              aria-label="{s.label}: on"
              checked={set.on}
              onchange={(e) => alertPrefs.set(s.id, { on: e.currentTarget.checked })}
            />
          </td>
          <td>
            <input
              type="range"
              min="0"
              max="100"
              step="5"
              aria-label="{s.label}: volume"
              value={set.volume}
              oninput={(e) => alertPrefs.set(s.id, { volume: Number(e.currentTarget.value) })}
              onchange={() => playSound(s.id)}
            />
          </td>
          <td><button type="button" onclick={() => playSound(s.id)}>Test</button></td>
        </tr>
      {/each}
    </tbody>
  </table>
</section>

<WatchlistPanel />

<section class="panel">
  <div class="panel-head"><h2>Appearance</h2></div>
  <fieldset class="settings-map">
    <legend>Colour theme</legend>
    <div class="segmented" role="radiogroup" aria-label="Colour theme">
      {#each THEMES as t (t.id)}
        <label class="segment" class:on={theme.choice === t.id}>
          <input
            type="radio"
            name="theme"
            value={t.id}
            checked={theme.choice === t.id}
            onchange={() => theme.set(t.id)}
          />
          {t.label}
        </label>
      {/each}
    </div>
    <p class="muted note">
      {#if theme.choice === "system"}
        Follows your computer's light or dark setting (showing {theme.resolved} now).
      {:else}
        Always {theme.choice}, whatever your computer is set to.
      {/if}
    </p>
  </fieldset>
  <fieldset class="settings-map">
    <legend>Operating panel</legend>
    <label class="check inline-check">
      <input type="checkbox" bind:checked={layout.panel} />
      Show the operating panel: a log form, the radio, UTC and local time, and the station checked
      against your log (F2 shows or hides it)
    </label>
    <div class="segmented" role="radiogroup" aria-label="Where the operating panel goes">
      {#each PANEL_PLACES as place (place)}
        <label class="segment" class:on={layout.place === place}>
          <input
            type="radio"
            name="panel-place"
            value={place}
            checked={layout.place === place}
            onchange={() => (layout.place = place)}
          />
          {PLACE_LABEL[place]}
        </label>
      {/each}
    </div>
    <p class="muted note">
      Automatic puts it beside the screens when the window is wide (3:2 or wider: 16:10, 16:9) and below them
      on a squarer one (4:3, 5:4).
    </p>
  </fieldset>
</section>

<section class="panel">
  <div class="panel-head"><h2>Map</h2></div>
  <fieldset class="settings-map">
    <legend>Centre the world map on</legend>
    <label class="choice">
      <input
        type="radio"
        name="map-centre"
        checked={mapPrefs.centre.kind === "station"}
        onchange={() => mapPrefs.setCentre({ kind: "station" })}
      />
      <span>
        My station's longitude
        {#if app.station?.grid_square}
          <span class="muted">(from grid square {app.station.grid_square})</span>
        {:else}
          <span class="muted">(needs a grid square above; until then the map centres on 0°)</span>
        {/if}
      </span>
    </label>
    <label class="choice">
      <input
        type="radio"
        name="map-centre"
        checked={mapPrefs.centre.kind === "longitude"}
        onchange={() => useFixedLongitude(fixedLon || "0")}
      />
      <span>A fixed longitude</span>
      <input
        type="number"
        min="-180"
        max="180"
        step="any"
        class="mono"
        bind:value={() => fixedLon, useFixedLongitude}
        onfocus={() => mapPrefs.centre.kind !== "longitude" && useFixedLongitude(fixedLon || "0")}
        aria-label="Longitude, degrees east (negative for west)"
      />
      {#if mapPrefs.centre.kind === "longitude" && !lonProblem}
        <span class="muted">{formatLongitude(mapPrefs.centre.lon)}</span>
      {/if}
    </label>
    {#if lonProblem}<p class="error-text note">{lonProblem}</p>{/if}
    <p class="muted note">The map can also be dragged to any longitude; its <em>Set default</em> button (the pin) saves where it is.</p>
  </fieldset>
</section>
