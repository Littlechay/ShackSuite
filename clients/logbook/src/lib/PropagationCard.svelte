<script lang="ts">
  // The propagation card: everything about the path to one station, opened from the station
  // menu without calling it or touching the radio. Opened on an empty place on the map, it
  // shows the path and the forecast to there, with no station to look up. Its country and what it would add, the
  // distance and heading, the forecast now and through the day with the bands heard on the
  // path in the last half hour marked, the slots and earlier QSOs. It floats over the screen
  // and stays open while you look round; Escape or × closes it.
  import { tick } from "svelte";
  import { FORECAST_BANDS, locatorToLatLon, pathBetween, type StationCheck } from "@shacksuite/ui";
  import StationCheckCard from "./StationCheckCard.svelte";
  import PathForecast from "./PathForecast.svelte";
  import { propCard, placeName } from "./propCard.svelte";
  import { mapPrefs } from "./map/prefs.svelte";
  import { app } from "./state.svelte";

  const target = $derived(propCard.target);
  const spot = $derived(target?.spot ?? null);
  const home = $derived(app.station?.grid_square ? locatorToLatLon(app.station.grid_square) : null);
  const spotPath = $derived(spot && home ? pathBetween(home, spot) : null);
  const km = (n: number) => `${Math.round(n).toLocaleString()} km`;
  const deg = (n: number) => `${String(Math.round(n) % 360).padStart(3, "0")}°`;
  let check = $state.raw<StationCheck | null>(null);
  let error = $state<string | null>(null);
  let closeButton: HTMLButtonElement | undefined = $state();

  const key = $derived(target ? [target.call, target.band ?? "", target.mode ?? "", target.grid ?? "", app.logVersion].join("|") : "");
  $effect(() => {
    if (!key || !target || target.spot || !app.connected) return;
    const api = app.api;
    const t = target;
    check = check?.call === t.call.toUpperCase() ? check : null;
    error = null;
    api
      .checkStation(t.call, t.band ?? "", t.mode ?? "", t.grid ?? "")
      .then((c) => {
        if (api === app.api && propCard.target === t) check = c;
      })
      .catch((e) => {
        if (propCard.target === t) error = e instanceof Error ? e.message : String(e);
      });
  });

  // Focus moves to the card when it opens on a new station or place.
  $effect(() => {
    if (target?.call || target?.spot) void tick().then(() => closeButton?.focus());
  });

  /** The band for the forecast map: the station's own, if the forecast covers it. */
  const mapBand = $derived(
    target?.band && FORECAST_BANDS.some((b) => b === target.band) ? target.band : mapPrefs.prop.forecastBand,
  );

  function forecastMap() {
    mapPrefs.setProp({ mode: "forecast", forecastBand: mapBand, hours: 0 });
    app.tab = "map";
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.key === "Escape") {
      e.stopPropagation();
      propCard.close();
    }
  }
</script>

{#if target}
  <div class="prop-card" role="dialog" aria-labelledby="prop-card-title" tabindex="-1" {onkeydown}>
    <div class="prop-card-head">
      <h2 id="prop-card-title">Propagation to <span class="mono">{spot ? placeName(spot) : target.call}</span></h2>
      {#if target.band || target.mode}
        <span class="muted small">{[target.band, target.mode].filter(Boolean).join(" ")}</span>
      {/if}
      <span class="grow"></span>
      <button class="dismiss" bind:this={closeButton} onclick={() => propCard.close()} aria-label="Close the propagation card" title="Close (Esc)"
        >×</button
      >
    </div>
    {#if !app.station?.grid_square}
      <p class="muted small">Set your grid square in Settings to see the forecast.</p>
    {/if}
    {#if spot}
      <div class="station-check">
        {#if spotPath}
          <div class="check-head">
            <span class="muted">No station here: the path to this place</span>
            <span class="mono check-path" title="Short path from your station">{km(spotPath.shortKm)} {deg(spotPath.shortBearing)}</span>
          </div>
          <div class="muted small">Long path {km(spotPath.longKm)} {deg(spotPath.longBearing)}</div>
        {/if}
        <PathForecast to={spot} />
      </div>
    {:else if check}
      <StationCheckCard {check} band={target.band ?? ""} grid={target.grid ?? ""} heard={target.heard ?? null} foldForecast={false} />
    {:else if error}
      <p class="error-text small">Couldn't check {target.call}: {error}</p>
    {:else}
      <p class="muted small">Looking {target.call} up…</p>
    {/if}
    <div class="prop-card-actions">
      <button onclick={forecastMap} title="Show the forecast for {mapBand} on the map, checked against live reports">
        Forecast map, {mapBand}
      </button>
      <span class="muted small">Opens the map with the {mapBand} forecast and the reports heard now, to compare.</span>
    </div>
  </div>
{/if}
