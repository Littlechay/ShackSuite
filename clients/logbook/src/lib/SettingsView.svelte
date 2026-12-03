<script lang="ts">
  import { untrack } from "svelte";
  import { ApiError, DEFAULT_SERVER_URL, type StationSettingsInput } from "@shacksuite/ui";
  import { app } from "./state.svelte";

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
