<script lang="ts">
  // The built-in model's forecast for the path from the station to another place: the
  // bands open now, and a chart of the UTC day (bands up the side, hours along the top),
  // each cell as strong as the chance of a usable signal. Bands heard on the path in the
  // last half hour are marked in the current hour, so the forecast can be checked against
  // what is happening. Greyline windows, the short spells at sunrise or sunset that whole
  // hours miss, are listed under the chart and marked in the hours they touch; one open now,
  // or the next, is named beside the bands.
  import { untrack } from "svelte";
  import {
    bandsHeardBetween,
    chanceWords,
    upcomingWindows,
    utcHhmm,
    windowCause,
    windowHours,
    windowMatters,
    windowOpen,
    windowText,
    stationBands,
    type GreylineWindow,
    type PathForecast,
    type PropPath,
  } from "@shacksuite/ui";
  import { app } from "./state.svelte";
  import { mapPrefs, FORECAST_SIGNALS, type ForecastSignal } from "./map/prefs.svelte";
  import { openExternal, VOACAP_URL } from "./external";

  let {
    to,
    name,
    compact = false,
  }: {
    /** Where to. */
    to: { lat: number; lon: number };
    /** The far station's callsign, for "VK3DCL's sunset". */
    name?: string;
    /** A line of the best bands now, with the day's chart behind a button. */
    compact?: boolean;
  } = $props();

  const SIGNAL_LABEL: Record<ForecastSignal, string> = { ssb: "SSB", cw: "CW", ft8: "FT8" };

  let forecast = $state.raw<PathForecast | null>(null);
  let heard = $state.raw<Set<string>>(new Set());
  let error = $state<string | null>(null);
  let open = $state(false);
  let hourTick = $state(0);
  /** The time now, moved on every minute so greyline windows open and close on time. */
  let nowMs = $state(Date.now());
  const showChart = $derived(!compact || open);

  // The forecast for this place and kind of signal, again every ten minutes (the hour moves
  // on and new ionosonde readings come in). Waits a moment so typing a call doesn't send a
  // request for every letter.
  const key = $derived(`${to.lat.toFixed(2)}/${to.lon.toFixed(2)}/${mapPrefs.prop.signal}`);
  $effect(() => {
    void [key, hourTick];
    if (!app.connected) return;
    const api = app.api;
    const signal = mapPrefs.prop.signal;
    const place = untrack(() => ({ lat: to.lat, lon: to.lon }));
    const timer = setTimeout(() => {
      api
        .getPathForecast(place, { mode: signal })
        .then((f) => {
          if (api === app.api) {
            forecast = f;
            error = null;
          }
        })
        .catch((e) => {
          forecast = null;
          error = e instanceof Error ? e.message : String(e);
        });
    }, 250);
    return () => clearTimeout(timer);
  });
  $effect(() => {
    const t = setInterval(() => hourTick++, 10 * 60_000);
    return () => clearInterval(t);
  });
  $effect(() => {
    const t = setInterval(() => (nowMs = Date.now()), 60_000);
    return () => clearInterval(t);
  });

  // Live reports on the path, while the chart is shown.
  $effect(() => {
    void key;
    if (!app.connected || !showChart || !forecast) return;
    const api = app.api;
    const ends = untrack(() => forecast && { from: forecast.from, to: forecast.to });
    if (!ends) return;
    const load = () =>
      api
        .getPropPaths({ minutes: 30 })
        .then((paths: PropPath[]) => {
          if (api === app.api) heard = bandsHeardBetween(paths, ends.from, ends.to);
        })
        .catch(() => {});
    void load();
    const t = setInterval(load, 60_000);
    return () => clearInterval(t);
  });

  /** The forecast's bands that the station works (all of them if none are chosen). */
  const worked = $derived(forecast ? stationBands(app.bands, forecast.now.bands.map((b) => b.band)) : []);
  /** Highest band first, as VOACAP draws it. */
  const rows = $derived([...worked].reverse());
  const nowHour = $derived(forecast ? Number(forecast.now.time.slice(11, 13)) : -1);
  const best = $derived(
    forecast
      ? [...forecast.now.bands]
          .filter((b) => b.reliability >= 25 && worked.includes(b.band))
          .sort((a, b) => b.reliability - a.reliability)
          .slice(0, compact ? 3 : 5)
      : [],
  );
  const cell = (band: string, hour: number) =>
    forecast?.hours[hour]?.bands.find((b) => b.band === band) ?? null;

  // Greyline windows that raise the chance enough to matter: those not yet closed, the one
  // open now (the strongest, if several), or else the next; and for the chart, each band's
  // windows by the hours they touch.
  const greyline = $derived((forecast?.greyline ?? []).filter((w) => worked.includes(w.band)));
  const windows = $derived(forecast ? upcomingWindows(greyline, nowMs) : []);
  const openNow = $derived(
    windows.filter((w) => windowOpen(w, nowMs)).sort((a, b) => b.gain_db - a.gain_db)[0] ?? null,
  );
  const next = $derived(openNow ? null : (windows[0] ?? null));
  const byCell = $derived.by(() => {
    const out = new Map<string, GreylineWindow[]>();
    if (!forecast?.hours[0]) return out;
    const dayStart = Date.parse(forecast.hours[0].time);
    for (const w of greyline.filter(windowMatters)) {
      for (const h of windowHours(w, dayStart)) {
        const key = `${w.band}/${h}`;
        out.set(key, [...(out.get(key) ?? []), w]);
      }
    }
    return out;
  });
  const there = $derived(name ?? "their");
  const greyTitle = (ws: readonly GreylineWindow[]) =>
    ws.length ? `. Greyline: ${ws.map((w) => windowText(w, there)).join("; ")}` : "";
  const strength = (pct: number) => (pct < 10 ? 0 : Math.round(12 + (pct / 100) * 63));
  const snrText = (snr: number | null | undefined) => (snr == null ? "" : `, ${snr > 0 ? "+" : ""}${snr} dB`);
  const hops = (n: number) => `${n} hop${n === 1 ? "" : "s"}`;
</script>

<div class="path-forecast" class:compact>
  {#if error}
    <span class="muted small">{error.includes("grid square") ? "Set your grid square to see the forecast" : "No forecast"}</span>
  {:else if forecast}
    <div class="pf-head">
      <span class="pf-title">Forecast now</span>
      <select
        class="compact"
        value={mapPrefs.prop.signal}
        onchange={(e) => mapPrefs.setProp({ signal: e.currentTarget.value as ForecastSignal })}
        aria-label="Kind of signal"
        title="The kind of signal: FT8 gets through when SSB can't"
      >
        {#each FORECAST_SIGNALS as m (m)}<option value={m}>{SIGNAL_LABEL[m]}</option>{/each}
      </select>
      {#each best as b (b.band)}
        <span class="pf-band" title="{b.band}: {b.reliability}%, {chanceWords(b.reliability)}{snrText(b.snr)}"
          >{b.band} <span class="mono">{b.reliability}%</span>{#if heard.has(b.band)}<span class="pf-heard" aria-label="heard now"
            ></span>{/if}</span
        >
      {:else}
        <span class="muted">no band likely</span>
      {/each}
      <span class="muted mono" title="MUF and LUF now; {hops(forecast.now.hops)} by the {forecast.now.layer} layer"
        >MUF {forecast.now.muf.toFixed(0)}{forecast.now.luf ? ` · LUF ${forecast.now.luf.toFixed(0)}` : ""} MHz</span
      >
      {#if openNow}
        <span class="pf-grey open" title="Greyline window open now: {windowText(openNow, there)}. Until {utcHhmm(openNow.end)} UTC"
          ><span class="pf-grey-mark" aria-hidden="true"></span>Greyline now: {openNow.band}
          <span class="mono">+{openNow.gain_db.toFixed(0)} dB</span></span
        >
      {:else if next}
        <span class="pf-grey" title="Next greyline window: {windowText(next, there)}"
          ><span class="pf-grey-mark" aria-hidden="true"></span>Greyline {next.band}
          <span class="mono">{utcHhmm(next.start)}</span></span
        >
      {/if}
      {#if compact}
        <button class="link" onclick={() => (open = !open)} aria-expanded={open}>{open ? "Hide day" : "Day chart"}</button>
      {/if}
    </div>
    {#if showChart}
      <table class="pf-chart" aria-label="Chance of a usable {SIGNAL_LABEL[forecast.mode]} signal by band and UTC hour">
        <thead>
          <tr>
            <th></th>
            {#each forecast.hours as _, h (h)}
              <th class:now={h === nowHour} scope="col">{h % 3 === 0 ? String(h).padStart(2, "0") : ""}</th>
            {/each}
          </tr>
        </thead>
        <tbody>
          {#each rows as band (band)}
            <tr>
              <th scope="row">{band.replace("m", "")}</th>
              {#each forecast.hours as _, h (h)}
                {@const c = cell(band, h)}
                {@const grey = byCell.get(`${band}/${h}`) ?? []}
                <td
                  class:now={h === nowHour}
                  class:heard={h === nowHour && heard.has(band)}
                  class:grey={grey.length > 0}
                  style="--strength: {strength(c?.reliability ?? 0)}%"
                  title="{String(h).padStart(2, '0')} UTC, {band}: {c?.reliability ?? 0}%, {chanceWords(c?.reliability ?? 0)}{snrText(c?.snr)}{h === nowHour && heard.has(band) ? '. Heard on this path in the last 30 minutes' : ''}{greyTitle(grey)}"
                ></td>
              {/each}
            </tr>
          {/each}
        </tbody>
      </table>
      {#if windows.length}
        <ul class="pf-windows small" aria-label="Greyline windows in the next 24 hours">
          {#each windows.slice(0, compact ? 4 : 8) as w (`${w.band}/${w.start}`)}
            <li class:open={windowOpen(w, nowMs)}>
              <span class="pf-grey-mark" aria-hidden="true"></span>
              <span class="mono">{w.band} {utcHhmm(w.start)}–{utcHhmm(w.end)}</span>
              <span class="muted">{windowCause(w, there)}</span>
              <span class="mono">+{w.gain_db.toFixed(0)} dB · {w.reliability_without}→{w.reliability}%</span>
              {#if windowOpen(w, nowMs)}<strong>open now</strong>{/if}
            </li>
          {/each}
        </ul>
      {/if}
      <div class="pf-foot muted small">
        <span>
          {Math.round(forecast.distance_km).toLocaleString()} km, {String(Math.round(forecast.bearing) % 360).padStart(3, "0")}°, short path.
          Built-in model, 100 W{heard.size ? "; dot: heard on this path in the last 30 min" : ""}{byCell.size
            ? "; corner: greyline window that hour"
            : ""}.
        </span>
        <button class="link" onclick={() => openExternal(VOACAP_URL)}>VOACAP Online</button>
      </div>
    {/if}
  {:else}
    <span class="muted small">Working out the forecast…</span>
  {/if}
</div>
