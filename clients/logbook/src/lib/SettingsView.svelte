<script lang="ts">
  import { untrack } from "svelte";
  import { ApiError, DEFAULT_SERVER_URL, type StationSettingsInput } from "@shacksuite/ui";
  import { formatLongitude } from "@shacksuite/ui";
  import { app } from "./state.svelte";
  import { mapPrefs } from "./map/prefs.svelte";
  import { theme, type ThemeChoice } from "./theme.svelte";
  import QrzSettingsPanel from "./QrzSettingsPanel.svelte";
  import PskReporterPanel from "./PskReporterPanel.svelte";
  import AwardsPanel from "./AwardsPanel.svelte";
  import { alertPrefs, playCallAlert } from "./alerts.svelte";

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
    });
  });

  function edited() {
    dirty = true;
    saved = false;
  }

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
        <input class="mono" bind:value={gridSquare} oninput={edited} placeholder="IO91wm" />
      </label>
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

<PskReporterPanel />

<AwardsPanel />

<section class="panel">
  <div class="panel-head"><h2>Alerts</h2></div>
  <p class="muted note">
    When a station calls you in WSJT-X or WS, a band across the top of every screen says so, with a button to answer,
    and the station gets a pulsing ring on the map.
  </p>
  <div class="row-actions">
    <label class="check">
      <input type="checkbox" checked={alertPrefs.sound} onchange={(e) => alertPrefs.setSound(e.currentTarget.checked)} />
      Play a sound when a station calls me
    </label>
    <button type="button" onclick={playCallAlert}>Play it now</button>
  </div>
</section>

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
    <p class="muted note">The map can also be dragged to any longitude; its <em>Make default</em> button saves where it is.</p>
  </fieldset>
</section>
