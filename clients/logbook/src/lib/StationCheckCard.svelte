<script lang="ts">
  // A callsign against the log: its country and what it would add on this band and mode,
  // the distance and beam heading, the entity's band and mode slots (confirmed solid, worked
  // hatched, as on the map), earlier QSOs with the callsign itself, and the propagation
  // forecast for the path.
  import { locatorToLatLon, pathBetween, placeStation, stationBands, type Position, type SlotState, type StationCheck } from "@shacksuite/ui";
  import NeedTags from "./NeedTags.svelte";
  import PathForecast from "./PathForecast.svelte";
  import { app } from "./state.svelte";

  let {
    check,
    band = "",
    grid = "",
    heard = null,
    compact = false,
    foldForecast = true,
  }: {
    check: StationCheck;
    /** The band being worked, picked out in the slots. */
    band?: string;
    /** The station's locator, if known, for a better distance than the country's middle. */
    grid?: string;
    /** Where the screen it came from placed the station (a point on the map, a spot), if it did. */
    heard?: Position | null;
    compact?: boolean;
    /** The forecast as band buttons and one band's next 24 hours, with the whole day's chart
     *  behind a button (the log forms); off for the full chart at once (the propagation card). */
    foldForecast?: boolean;
  } = $props();

  const home = $derived(app.station?.grid_square ? locatorToLatLon(app.station.grid_square) : null);
  // Placed as the map places it (app.place), so the distance is the same on every screen.
  // A position the caller already has (a point on the map) comes first.
  const there = $derived(
    heard ? placeStation({ heard, grid, entity: check.entity }) : app.place(check.call, grid, check.entity),
  );
  const path = $derived(home && there ? pathBetween(home, there) : null);
  const placedBy = $derived(
    there?.by === "dxcc" ? "to the middle of its country" : there?.by === "callbook" ? "to its callbook locator" : "to its locator",
  );

  /** The slots on the station's bands (and the band being worked). */
  const slots = $derived.by(() => {
    const shown = stationBands(app.bands, check.history.slots.map((s) => s.band), band);
    return check.history.slots.filter((s) => shown.includes(s.band));
  });

  const ROWS: { key: "cw" | "phone" | "digital"; label: string }[] = [
    { key: "cw", label: "CW" },
    { key: "phone", label: "Ph" },
    { key: "digital", label: "Dig" },
  ];
  const cellText: Record<SlotState, string> = {
    none: "not worked",
    worked: "worked, not confirmed",
    confirmed: "confirmed",
  };
  const km = (n: number) => `${Math.round(n).toLocaleString()} km`;
  const deg = (n: number) => `${String(Math.round(n) % 360).padStart(3, "0")}°`;
  const qsoWord = (n: number) => `${n} QSO${n === 1 ? "" : "s"}`;
</script>

<div class="station-check" class:compact aria-label="{check.call} against the log">
  <div class="check-head">
    <span class="check-country" title={check.entity ? `${check.entity.name} (${check.entity.prefix}), ${check.entity.continent}` : ""}>
      {check.entity?.name ?? "Country not known"}
    </span>
    {#if check.entity}
      <span class="muted">CQ {check.entity.cq_zone} · ITU {check.entity.itu_zone}</span>
    {/if}
    {#if path}
      <span class="mono check-path" title="Short path from your station ({placedBy})">
        {there?.by === "dxcc" ? "≈" : ""}{km(path.shortKm)} {deg(path.shortBearing)}
      </span>
    {/if}
  </div>
  <NeedTags tier={check.tier} needs={check.needs} max={compact ? 3 : 6} short={compact} watch={check.watch} />
  {#if home && there}
    <PathForecast to={{ lat: there.lat, lon: there.lon }} name={check.call} {compact} folded={foldForecast} {band} />
  {/if}

  {#if slots.length > 0}
    <table class="slots" aria-label="{check.entity?.name ?? check.call}: band and mode slots">
      <thead>
        <tr>
          <th></th>
          {#each slots as s (s.band)}
            <th class:here={s.band === band} scope="col">{s.band.replace("m", "")}</th>
          {/each}
        </tr>
      </thead>
      <tbody>
        {#each ROWS as row (row.key)}
          <tr>
            <th scope="row">{row.label}</th>
            {#each slots as s (s.band)}
              <td
                class="slot {s[row.key]}"
                class:here={s.band === band}
                title="{s.band} {row.label === 'Ph' ? 'phone' : row.label === 'Dig' ? 'digital' : 'CW'}: {cellText[s[row.key]]}"
              ></td>
            {/each}
          </tr>
        {/each}
      </tbody>
    </table>
  {/if}

  <div class="check-history muted">
    {#if check.history.call_qsos > 0}
      <span>
        <strong class="mono">{check.call}</strong>: {qsoWord(check.history.call_qsos)}, last
        {check.history.qsos[0]?.date}
        {check.history.qsos[0]?.band ?? ""}
        {check.history.qsos[0]?.mode}{check.history.qsos.some((q) => q.confirmed) ? " · confirmed" : ""}
      </span>
    {:else}
      <span>First QSO with {check.call}</span>
    {/if}
    {#if check.entity}
      <span>{check.entity.name}: {check.history.entity_qsos > 0 ? qsoWord(check.history.entity_qsos) : "never worked"}</span>
    {/if}
  </div>
</div>
