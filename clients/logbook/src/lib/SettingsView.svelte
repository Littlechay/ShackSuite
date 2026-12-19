<script lang="ts">
  import { untrack } from "svelte";
  import { ApiError, DEFAULT_SERVER_URL, HF_BANDS, VHF_BANDS, type StationSettingsInput } from "@shacksuite/ui";
  import { formatLongitude } from "@shacksuite/ui";
  import { locatorHere, position } from "./position.svelte";
  import { app } from "./state.svelte";
  import { AutoSave } from "./autosave.svelte";
  import SaveState from "./SaveState.svelte";
  import { mapPrefs } from "./map/prefs.svelte";
  import { theme, type ThemeChoice } from "./theme.svelte";
  import QrzSettingsPanel from "./QrzSettingsPanel.svelte";
  import EquipmentPanel from "./EquipmentPanel.svelte";
  import QrzJobsPanel from "./QrzJobsPanel.svelte";
  import LotwPanel from "./LotwPanel.svelte";
  import EqslPanel from "./EqslPanel.svelte";
  import ClublogPanel from "./ClublogPanel.svelte";
  import PskReporterPanel from "./PskReporterPanel.svelte";
  import AwardsPanel from "./AwardsPanel.svelte";
  import { SOUNDS, alertPrefs, playSound } from "./alerts.svelte";
  import WatchlistPanel from "./WatchlistPanel.svelte";
  import { layout, PANEL_PLACES, type PanelPlace } from "./layoutPrefs.svelte";
  import { display, ZOOMS, type DensityChoice, type Dock } from "./display.svelte";
  import { inTauri } from "./windowCtl";
  import { profiles, type LayoutProfile } from "./profiles.svelte";

  const DENSITIES: { id: DensityChoice; label: string }[] = [
    { id: "auto", label: "Automatic" },
    { id: "compact", label: "Compact" },
    { id: "comfy", label: "Comfy" },
  ];
  const DOCKS: { id: Dock; label: string }[] = [
    { id: "none", label: "Normal window" },
    { id: "strip", label: "Side strip" },
    { id: "bar", label: "Log bar" },
  ];
  const windowed = inTauri();

  let newProfile = $state("");
  async function useProfile(name: string) {
    try {
      const note = await profiles.apply(name);
      app.showNotice(note ?? `Layout: ${name}`, note ? 8 : 3, !!note);
    } catch (e) {
      app.showNotice(`Couldn't use ${name}: ${e instanceof Error ? e.message : e}`, 6, true);
    }
  }
  const DOCK_WORDS: Record<Dock, string> = { none: "", strip: "side strip", bar: "log bar" };
  const THEME_WORDS: Record<ThemeChoice, string> = { system: "system theme", light: "light", dark: "dark", contrast: "high contrast" };
  function profileSummary(p: LayoutProfile): string {
    return [
      DOCK_WORDS[p.dock] || (p.window ? `${Math.round(p.window.width)}×${Math.round(p.window.height)}` : ""),
      p.density === "auto" ? "" : p.density,
      p.zoom === 1 ? "" : `text ${Math.round(p.zoom * 100)}%`,
      THEME_WORDS[p.theme],
      p.panel ? "" : "no panel",
    ]
      .filter(Boolean)
      .join(" · ");
  }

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
    { id: "contrast", label: "High contrast" },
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
      void stationSave.request();
      hereNote = `This computer is in ${gridSquare}.`;
    } catch (e) {
      hereNote = `Couldn't find the position: ${e instanceof Error ? e.message : String(e)}`;
    } finally {
      locating = false;
    }
  }

  function edited() {
    dirty = true;
    saved = false;
    stationSave.edited();
  }

  function toggleBand(band: string) {
    bands = bands.includes(band) ? bands.filter((b) => b !== band) : [...bands, band];
    edited();
    void stationSave.request();
  }

  const BAND_GROUPS = [
    { label: "LF to HF", bands: HF_BANDS },
    { label: "VHF and up", bands: VHF_BANDS },
  ];

  function opt(text: string): string | null {
    const t = text.trim();
    return t === "" ? null : t;
  }

  /** Saves the station settings; changes are saved as they are made (see `AutoSave`). */
  async function saveStation(): Promise<boolean> {
    const at = stationSave.edits;
    const dxccNumber = dxcc.trim() === "" ? null : Number(dxcc);
    if (dxccNumber !== null && !Number.isInteger(dxccNumber)) {
      problems = ["DXCC must be a whole number"];
      return false;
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
      // Edits made while this save ran are saved by the next one; until then the form
      // keeps them rather than refilling from the server.
      if (stationSave.edits === at) dirty = false;
      app.station = await app.api.putStation(input);
      problems = [];
      saved = true;
      return true;
    } catch (e) {
      saved = false;
      dirty = true;
      problems = e instanceof ApiError ? e.message.split("; ") : [String(e)];
      return false;
    } finally {
      busy = false;
    }
  }
  const stationSave = new AutoSave(saveStation);
</script>

<section class="panel">
  <div class="panel-head"><h2>Layout and appearance</h2></div>
  <fieldset class="settings-map">
    <legend>Layout profiles</legend>
    {#if profiles.list.length}
      <ul class="profile-list">
        {#each profiles.list as p (p.name)}
          <li class:current={profiles.current === p.name}>
            <span class="profile-name">{p.name}</span>
            <span class="muted small">{profileSummary(p)}</span>
            <span class="grow"></span>
            <button type="button" class="primary" onclick={() => void useProfile(p.name)}>Use</button>
            <button type="button" onclick={() => void profiles.saveAs(p.name)} title="Save the layout as it is now over {p.name}">Update</button>
            <button type="button" class="link" onclick={() => profiles.remove(p.name)} aria-label="Delete {p.name}">Delete</button>
          </li>
        {/each}
      </ul>
    {/if}
    <form class="profile-new" onsubmit={(e) => { e.preventDefault(); void profiles.saveAs(newProfile).then(() => (newProfile = "")); }}>
      <input bind:value={newProfile} placeholder="Home shack, Portable…" aria-label="Name for a new layout profile" autocomplete="off" />
      <button type="submit" disabled={!newProfile.trim()}>Save the layout now</button>
    </form>
    <p class="muted note">
      A profile keeps the window's place and size (or that it is docked), the size of controls and text, the
      colour theme and the operating panel, so one click sets the Logbook up for the shack or for a laptop
      in the field.
    </p>
  </fieldset>
  {#if windowed}
    <fieldset class="settings-map">
      <legend>Window</legend>
      <div class="segmented" role="radiogroup" aria-label="Window layout">
        {#each DOCKS as t (t.id)}
          <label class="segment" class:on={display.dock === t.id}>
            <input
              type="radio"
              name="dock"
              value={t.id}
              checked={display.dock === t.id}
              onchange={() => void display.setDock(t.id).catch((e) => app.showNotice(`Couldn't move the window: ${e instanceof Error ? e.message : e}`, 6, true))}
            />
            {t.label}
          </label>
        {/each}
      </div>
      <p class="muted note">
        The side strip is a narrow window down the right of the screen, and the log bar a short one along the
        bottom, both kept on top, for sharing one screen with WSJT-X. Normal window puts it back as it was. Any
        window narrower than 520 pixels, or shorter than 300, takes the same shape.
      </p>
      <label class="check inline-check">
        <input type="checkbox" checked={display.onTop} onchange={(e) => void display.setOnTop(e.currentTarget.checked)} />
        Keep the Logbook on top of other windows
      </label>
    </fieldset>
  {/if}
  <fieldset class="settings-map">
    <legend>Size of controls</legend>
    <div class="segmented" role="radiogroup" aria-label="Size of controls">
      {#each DENSITIES as t (t.id)}
        <label class="segment" class:on={display.densityChoice === t.id}>
          <input
            type="radio"
            name="density"
            value={t.id}
            checked={display.densityChoice === t.id}
            onchange={() => (display.densityChoice = t.id)}
          />
          {t.label}
        </label>
      {/each}
    </div>
    <p class="muted note">
      {#if display.densityChoice === "auto"}
        Compact with a mouse, Comfy (larger buttons and fields, easy to touch) on a touch screen. Using
        {display.density === "comfy" ? "Comfy" : "Compact"} now{display.touch ? ", as this is a touch screen" : ""}.
      {:else if display.densityChoice === "compact"}
        Smaller buttons and fields and less space between them, to fit more on a small screen.
      {:else}
        Larger buttons and fields, at least a fingertip high.
      {/if}
      Text stays the same size: for that, use Text size below.
    </p>
  </fieldset>
  <fieldset class="settings-map">
    <legend>Text size</legend>
    <div class="zoom-row">
      <button type="button" onclick={() => void display.stepZoom(-1)} disabled={display.zoom <= ZOOMS[0]} aria-label="Smaller">A−</button>
      <span class="mono zoom-now" aria-live="polite">{Math.round(display.zoom * 100)}%</span>
      <button type="button" onclick={() => void display.stepZoom(1)} disabled={display.zoom >= ZOOMS[ZOOMS.length - 1]} aria-label="Larger">A+</button>
      <button type="button" class="link" onclick={() => void display.setZoomTo(1)} disabled={display.zoom === 1}>Reset</button>
    </div>
    <p class="muted note">Everything larger or smaller: Ctrl + and Ctrl − anywhere, Ctrl 0 to go back to 100%.</p>
  </fieldset>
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
      {:else if theme.choice === "contrast"}
        White on black with strong lines and brighter colours, whatever your computer is set to: for bright daylight or tired eyes.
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
  <form class="entry" onsubmit={stationSave.onsubmit} onchange={stationSave.onchange}>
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
        <button type="button" class="link" onclick={() => { bands = []; edited(); void stationSave.request(); }} disabled={bands.length === 0}
          >Show every band</button
        >
      </div>
    </fieldset>
    <div class="actions">
      <SaveState auto={stationSave} />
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

<EquipmentPanel />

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
