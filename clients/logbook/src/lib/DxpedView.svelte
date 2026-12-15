<!--
  DXpeditions: the operations on the air now that have actually been reported within the
  window (15 minutes to 3 hours), one row per call, band and mode, with the frequency, where
  it is being heard, whether this station heard it, and the model's forecast for the path to
  this station on that band. Below: the followed calls not heard in the window, every
  operation known, and how each source is doing. The server does the collecting (see
  crates/shack-server/src/dxped.rs); this screen asks again for its window whenever the server
  says something changed, and once a minute so ages stay true.
-->
<script lang="ts">
  import { onMount, untrack } from "svelte";
  import {
    subscribeEvents,
    type DxpedActivity,
    type DxpedActivityRow,
    type DxpedManualEntry,
    type DxpedStatus,
    type Dxpedition,
    type SightingSource,
  } from "@shacksuite/ui";
  import { app } from "./state.svelte";

  const WINDOWS = [
    { minutes: 15, label: "15 min" },
    { minutes: 30, label: "30 min" },
    { minutes: 60, label: "1 h" },
    { minutes: 180, label: "3 h" },
  ] as const;
  const GROUPS = [
    { id: "", label: "All modes" },
    { id: "cw", label: "CW" },
    { id: "phone", label: "Phone" },
    { id: "digital", label: "Digital" },
  ] as const;
  const SOURCES: readonly { id: SightingSource; label: string; short: string; title: string }[] = [
    { id: "local", label: "Heard here", short: "Here", title: "Decoded by your own WSJT-X (or WS)" },
    { id: "cluster", label: "Cluster", short: "Clu", title: "Spotted by a person on the DX cluster" },
    { id: "rbn", label: "Skimmers", short: "RBN", title: "Reverse Beacon Network skimmers (CW, RTTY, FT8)" },
    { id: "pskreporter", label: "PSK Reporter", short: "PSK", title: "Reception reports to PSK Reporter" },
  ];
  const HF = ["160m", "80m", "60m", "40m", "30m", "20m", "17m", "15m", "12m", "10m", "6m"];

  const KEY = "shacksuite.dxped.view";
  type Prefs = { minutes: number; group: string; bands: string[]; sources: SightingSource[] };
  function loadPrefs(): Prefs {
    try {
      const p = JSON.parse(localStorage.getItem(KEY) ?? "{}") as Partial<Prefs>;
      return {
        minutes: WINDOWS.some((w) => w.minutes === p.minutes) ? (p.minutes as number) : 30,
        group: typeof p.group === "string" ? p.group : "",
        bands: Array.isArray(p.bands) ? p.bands : [],
        sources: Array.isArray(p.sources) ? p.sources : [],
      };
    } catch {
      return { minutes: 30, group: "", bands: [], sources: [] };
    }
  }
  const prefs = $state<Prefs>(loadPrefs());
  $effect(() => {
    const p = $state.snapshot(prefs);
    try {
      localStorage.setItem(KEY, JSON.stringify(p));
    } catch {
      // Storage unavailable: the choice lasts until the window closes.
    }
  });

  let status = $state<DxpedStatus | null>(null);
  let activity = $state<DxpedActivity | null>(null);
  let directory = $state<Dxpedition[]>([]);
  let problem = $state<string | null>(null);
  let busy = $state(false);
  let showAll = $state(false);
  let draft = $state<DxpedManualEntry>({ call: "", entity: null, start: null, end: null, note: null, hidden: false });

  const enabled = $derived(status?.settings.enabled ?? false);
  const bandList = $derived(app.bands.length ? HF.filter((b) => app.bands.includes(b)) : HF);
  const entityOf = $derived(new Map(directory.map((d) => [d.call, d])));

  async function loadActivity() {
    const api = app.api;
    try {
      const a = await api.getDxpedActivity({
        minutes: prefs.minutes,
        bands: prefs.bands,
        modes: prefs.group ? [prefs.group] : [],
        sources: prefs.sources,
      });
      if (api !== app.api) return;
      activity = a;
      problem = null;
    } catch (e) {
      problem = e instanceof Error ? e.message : String(e);
    }
  }

  async function loadAll() {
    const api = app.api;
    try {
      const [s, d] = await Promise.all([api.getDxpedStatus(), api.getDxpedDirectory()]);
      if (api !== app.api) return;
      status = s;
      directory = d;
      if (s.settings.enabled) await loadActivity();
      problem = null;
    } catch (e) {
      problem = e instanceof Error ? e.message : String(e);
    }
  }

  $effect(() => {
    void app.serverUrl;
    if (app.connected) untrack(() => void loadAll());
  });
  // Ask again when the window or filters change.
  $effect(() => {
    void [prefs.minutes, prefs.group, prefs.bands.length, prefs.sources.length, ...prefs.bands, ...prefs.sources];
    if (app.connected && untrack(() => enabled)) untrack(() => void loadActivity());
  });

  onMount(() => {
    // The server says when something changed, at most every five seconds; gather a burst.
    let pending: ReturnType<typeof setTimeout> | null = null;
    let n = 0;
    const stop = subscribeEvents(app.serverUrl, {
      onDxpedChanged: () => {
        if (pending) return;
        pending = setTimeout(() => {
          pending = null;
          n += 1;
          // The directory and sources change rarely: every sixth time is plenty.
          if (n % 6 === 0) void loadAll();
          else if (enabled) void loadActivity();
        }, 800);
      },
    });
    const clock = setInterval(() => {
      if (enabled) void loadActivity();
    }, 60_000);
    return () => {
      stop();
      clearInterval(clock);
      if (pending) clearTimeout(pending);
    };
  });

  async function setSettings(change: Partial<DxpedStatus["settings"]>) {
    if (!status) return;
    busy = true;
    try {
      await app.api.putDxpedSettings({ ...status.settings, ...change });
      await loadAll();
    } catch (e) {
      problem = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }

  async function saveEntry(entry: DxpedManualEntry) {
    busy = true;
    try {
      await app.api.putDxpedManual(entry);
      await loadAll();
      return true;
    } catch (e) {
      problem = e instanceof Error ? e.message : String(e);
      return false;
    } finally {
      busy = false;
    }
  }

  async function addDraft(event: SubmitEvent) {
    event.preventDefault();
    const clean = (s: string | null | undefined) => (s && s.trim() ? s.trim() : null);
    const ok = await saveEntry({
      call: draft.call.trim().toUpperCase(),
      entity: clean(draft.entity),
      start: clean(draft.start),
      end: clean(draft.end),
      note: clean(draft.note),
      hidden: false,
    });
    if (ok) draft = { call: "", entity: null, start: null, end: null, note: null, hidden: false };
  }

  async function removeEntry(call: string) {
    busy = true;
    try {
      await app.api.deleteDxpedManual(call);
      await loadAll();
    } catch (e) {
      problem = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }

  function toggleIn<T>(list: T[], item: T): T[] {
    return list.includes(item) ? list.filter((x) => x !== item) : [...list, item];
  }

  // ---- Formatting --------------------------------------------------------------------------

  const hhmm = (iso: string | null | undefined) => (iso ? `${iso.slice(11, 16)}` : "");
  function ago(minutes: number): string {
    if (minutes < 1) return "now";
    if (minutes < 60) return `${minutes} min ago`;
    const h = Math.floor(minutes / 60);
    const m = minutes % 60;
    return m ? `${h} h ${m} min ago` : `${h} h ago`;
  }
  function since(iso: string | null | undefined): string {
    if (!iso) return "";
    const t = Date.parse(iso);
    return Number.isFinite(t) ? ago(Math.max(0, Math.round((Date.now() - t) / 60_000))) : "";
  }
  const khz = (f: number | null | undefined) => (f == null ? "—" : f.toFixed(1));
  const db = (n: number | null | undefined) => (n == null ? "" : `${n > 0 ? "+" : n < 0 ? "−" : ""}${Math.abs(n)} dB`);
  const km = (n: number) => `${Math.round(n).toLocaleString("en-GB")} km`;

  /** The forecast's chance in words as well as a number, so colour is never the only signal. */
  function chanceWord(p: number): { word: string; cls: string } {
    if (p >= 70) return { word: "Good", cls: "good" };
    if (p >= 40) return { word: "Fair", cls: "fair" };
    if (p >= 15) return { word: "Poor", cls: "poor" };
    return { word: "Closed", cls: "closed" };
  }

  function sourceShort(s: SightingSource): string {
    return SOURCES.find((x) => x.id === s)?.short ?? s;
  }

  /** Tuning only makes sense where you would call on the frequency heard: not for FT8 Foxes,
   *  whose Hounds call elsewhere, which WSJT-X's Hound mode handles. */
  const tunable = (r: DxpedActivityRow) =>
    app.rig?.link === "connected" && r.freq_khz != null && !["FT8", "FT4"].includes(r.mode ?? "");
  const rigMode = (r: DxpedActivityRow) => (r.mode === "SSB" ? ((r.freq_khz ?? 0) < 10_000 ? "LSB" : "USB") : r.mode);

  const stateLabel: Record<string, string> = { on_now: "On now", upcoming: "Upcoming", ended: "Ended" };
  const sourceStateLabel = (s: string) =>
    ({ off: "off", waiting: "waiting", ok: "up to date", connecting: "connecting…", connected: "connected", retrying: "retrying", error: "failed" })[s] ?? s;
  const NAMES: Record<string, string> = {
    ng3k: "NG3K announcements",
    clublog: "Club Log expeditions",
    livestreams: "Club Log Live Streams",
    pskreporter: "PSK Reporter",
    rbn_cw: "RBN CW/RTTY",
    rbn_ft8: "RBN FT8",
    cluster: "DX cluster",
    wsjtx: "WSJT-X decodes",
    rbn: "Skimmer spots",
  };

  const listed = $derived(showAll ? directory : directory.filter((d) => d.state === "on_now" || d.hidden));
</script>

<section class="panel dxped">
  <div class="panel-head">
    <h2>DXpeditions</h2>
    {#if status && enabled}
      <span class="muted summary" aria-live="polite">
        Following {status.followed.length} call{status.followed.length === 1 ? "" : "s"}
        {#if activity}· {activity.rows.length} heard in the last {WINDOWS.find((w) => w.minutes === activity?.minutes)?.label ?? `${activity.minutes} min`}{/if}
      </span>
    {/if}
    <span class="grow"></span>
    <button type="button" class="link help-link" onclick={() => app.openHelp("17-dxpeditions", null)}>Help</button>
  </div>

  {#if problem}<p class="error-text" role="alert">{problem}</p>{/if}

  {#if status && !enabled}
    <div class="off-card">
      <p>
        Follow the DXpeditions that are on the air now, and see where each is being heard, from the DX cluster, the
        Reverse Beacon Network's skimmers, PSK Reporter and your own WSJT-X, with a forecast for the path to your
        station.
      </p>
      <p class="muted">
        The server reads NG3K's announcements and Club Log's expedition list, and while something is followed keeps a
        connection to PSK Reporter's live feed and two to the RBN. Only the DXpeditions' callsigns are asked for, and
        your callsign is sent to log in to the RBN. Nothing is added to the log.
      </p>
      <button type="button" class="primary" disabled={busy || !app.connected} onclick={() => void setSettings({ enabled: true })}
        >Switch on</button
      >
    </div>
  {:else if status}
    <!-- Filters: one compact bar, all real buttons with pressed states. -->
    <div class="filters" role="group" aria-label="What to show">
      <div class="seg" role="radiogroup" aria-label="Heard within">
        {#each WINDOWS as w (w.minutes)}
          <button
            type="button"
            class="chip"
            class:on={prefs.minutes === w.minutes}
            role="radio"
            aria-checked={prefs.minutes === w.minutes}
            onclick={() => (prefs.minutes = w.minutes)}>{w.label}</button
          >
        {/each}
      </div>
      <div class="seg" role="radiogroup" aria-label="Modes">
        {#each GROUPS as g (g.id)}
          <button
            type="button"
            class="chip"
            class:on={prefs.group === g.id}
            role="radio"
            aria-checked={prefs.group === g.id}
            onclick={() => (prefs.group = g.id)}>{g.label}</button
          >
        {/each}
      </div>
      <div class="seg" aria-label="Bands">
        <button type="button" class="chip" class:on={prefs.bands.length === 0} aria-pressed={prefs.bands.length === 0} onclick={() => (prefs.bands = [])}
          >All bands</button
        >
        {#each bandList as b (b)}
          <button
            type="button"
            class="chip"
            class:on={prefs.bands.includes(b)}
            aria-pressed={prefs.bands.includes(b)}
            onclick={() => (prefs.bands = toggleIn(prefs.bands, b))}>{b}</button
          >
        {/each}
      </div>
      <div class="seg" aria-label="Sources">
        {#each SOURCES as s (s.id)}
          <button
            type="button"
            class="chip"
            class:on={prefs.sources.includes(s.id)}
            aria-pressed={prefs.sources.includes(s.id)}
            title="Only {s.title.toLowerCase()} (none chosen: all sources)"
            onclick={() => (prefs.sources = toggleIn(prefs.sources, s.id))}>{s.label}</button
          >
        {/each}
      </div>
    </div>

    {#if activity?.no_station}
      <p class="muted note">Set your grid square under Settings → Station for forecasts and distances.</p>
    {/if}

    <div class="table-wrap">
      <table class="rows">
        <thead>
          <tr>
            <th scope="col">Call</th>
            <th scope="col">Band · mode</th>
            <th scope="col" class="num">kHz</th>
            <th scope="col">Last heard</th>
            <th scope="col">Where heard</th>
            <th scope="col">Forecast to you</th>
            <th scope="col"><span class="sr-only">Actions</span></th>
          </tr>
        </thead>
        <tbody>
          {#each activity?.rows ?? [] as r (`${r.call}/${r.band}/${r.mode ?? "?"}`)}
            {@const d = entityOf.get(r.call)}
            {@const f = r.forecast}
            <tr class:here={r.heard_here}>
              <td>
                <strong class="mono call">{r.call}</strong>
                {#if r.reported_as.length}<span class="muted small"> also {r.reported_as.join(", ")}</span>{/if}
                <div class="muted small">{[d?.entity, d?.qsl ? `QSL ${d.qsl}` : null].filter(Boolean).join(" · ")}</div>
              </td>
              <td>
                <span class="band-swatch" style="background: var(--band-{r.band}, var(--line))" aria-hidden="true"></span>
                {r.band} · {r.mode ?? "mode?"}
              </td>
              <td class="num mono">
                {khz(r.freq_khz)}
                {#if r.comment}<div class="muted small comment" title="The latest cluster comment">“{r.comment}”</div>{/if}
              </td>
              <td>
                {ago(r.age_minutes)} <span class="muted small">({hhmm(r.last_heard)}Z)</span>
                <div class="muted small">
                  {[
                    `${r.reports} report${r.reports === 1 ? "" : "s"}`,
                    r.hearers ? `${r.hearers} station${r.hearers === 1 ? "" : "s"}` : null,
                    r.sources.map(sourceShort).join(" "),
                  ]
                    .filter(Boolean)
                    .join(" · ")}
                </div>
              </td>
              <td>
                {#if r.heard_here}
                  <div class="heard-here"><span aria-hidden="true">★</span> Heard here {db(r.here_snr)}</div>
                {/if}
                {#if r.continents.length}
                  <ul class="conts" aria-label="Reports by continent">
                    {#each r.continents.slice(0, 5) as c (c.continent)}
                      <li title="{c.reports} reports from {c.stations} stations{c.best_snr != null ? `, best ${db(c.best_snr)}` : ''}">
                        {c.continent} <span class="count">{c.stations}</span>
                      </li>
                    {/each}
                  </ul>
                {/if}
                {#if r.nearest}
                  <div class="muted small">
                    Nearest: <span class="mono">{r.nearest.call}</span>, {km(r.nearest.km)}{r.nearest.snr != null ? `, ${db(r.nearest.snr)}` : ""}
                  </div>
                {/if}
              </td>
              <td>
                {#if f}
                  {@const c = chanceWord(f.reliability)}
                  <div class="chance {c.cls}">
                    <span class="meter" aria-hidden="true"><span style="width: {f.reliability}%"></span></span>
                    <strong>{c.word}</strong> {f.reliability}%{#if f.snr != null}<span class="muted small"> · {db(Math.round(f.snr))}</span>{/if}
                  </div>
                  <div class="muted small next" title="The chance at each of the next six hours (UTC)">
                    Next 6 h: {f.next_hours.map((h) => `${h.reliability}`).join(" · ")}%
                  </div>
                  <div class="muted small">
                    {[
                      f.greyline
                        ? `Greyline ${hhmm(f.greyline.start)}–${hhmm(f.greyline.end)}Z: ${f.greyline.reliability_without}→${f.greyline.reliability}%`
                        : f.best_hour && f.best_hour.reliability > f.reliability
                          ? `Best ${hhmm(f.best_hour.time)}Z (${f.best_hour.reliability}%)`
                          : null,
                      `${km(f.distance_km)}, ${f.bearing}°${f.placed_by === "entity" ? " ≈" : ""}`,
                    ]
                      .filter(Boolean)
                      .join(" · ")}
                  </div>
                {:else}
                  <span class="muted small">{r.band === "2m" || r.band === "70cm" ? "Not modelled above 6 m" : "—"}</span>
                {/if}
              </td>
              <td class="actions">
                {#if tunable(r)}
                  <button type="button" onclick={() => void app.tune((r.freq_khz ?? 0) * 1000, rigMode(r), r.call)} title="Tune the radio to {khz(r.freq_khz)} kHz"
                    >Tune</button
                  >
                {/if}
                {#if d?.link}<a href={d.link} target="_blank" rel="noreferrer" title="More about {r.call}">Info</a>{/if}
                {#if d?.livestream}<a href={d.livestream} target="_blank" rel="noreferrer" title="Club Log Live Stream">Live log</a>{/if}
              </td>
            </tr>
          {:else}
            <tr>
              <td colspan="7" class="empty">
                {#if status.followed.length === 0}
                  No DXpeditions are followed yet. They appear once announced or active in Club Log, or add one below.
                {:else}
                  None of the {status.followed.length} followed calls has been reported in this window{prefs.bands.length || prefs.group || prefs.sources.length ? " with these filters" : ""}.
                {/if}
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>

    {#if activity && activity.quiet.length}
      <p class="quiet muted">
        <strong>Not heard in this window:</strong>
        {#each activity.quiet as q, i (q.call)}
          {@const extra = [q.entity, q.last_heard ? `last heard ${since(q.last_heard)}` : null].filter(Boolean).join(", ")}
          {i ? ", " : ""}<span class="mono">{q.call}</span>{extra ? ` (${extra})` : ""}
        {/each}
      </p>
    {/if}

    <details class="dir" bind:open={showAll}>
      <summary>All operations ({directory.length}) and calls you added</summary>
      <div class="table-wrap">
        <table>
          <thead>
            <tr><th>Call</th><th>Entity</th><th>Dates</th><th>Status</th><th>QSL</th><th>Notes</th><th></th></tr>
          </thead>
          <tbody>
            {#each listed as d (d.call)}
              <tr class:hidden-row={d.hidden}>
                <td class="mono">{d.call}</td>
                <td>{d.entity ?? ""}</td>
                <td class="small">{d.start ?? "?"} – {d.end ?? "?"}</td>
                <td class="small">
                  {d.hidden ? "Hidden" : stateLabel[d.state]}{d.followed ? " · followed" : ""}
                  {#if d.clublog_last_qso}<div class="muted">Club Log: last QSO {since(d.clublog_last_qso)}</div>{/if}
                </td>
                <td class="small">{d.qsl ?? ""}</td>
                <td class="small notes">{d.info ?? ""}{#if d.reported_by}{" "}<span class="muted">— {d.reported_by}</span>{/if}</td>
                <td class="actions">
                  {#if d.sources.includes("manual") && !d.sources.includes("ng3k") && !d.sources.includes("clublog")}
                    <button type="button" disabled={busy} onclick={() => void removeEntry(d.call)}>Remove</button>
                  {:else if d.hidden}
                    <button type="button" disabled={busy} onclick={() => void removeEntry(d.call)}>Show</button>
                  {:else}
                    <button type="button" disabled={busy} onclick={() => void saveEntry({ call: d.call, entity: null, start: null, end: null, note: null, hidden: true })}
                      >Hide</button
                    >
                  {/if}
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
      <form class="add" onsubmit={addDraft}>
        <h3>Add a call</h3>
        <label>Call <input class="mono" bind:value={draft.call} required maxlength="16" placeholder="VP8TAA" /></label>
        <label>Entity <input bind:value={draft.entity} placeholder="Falkland Is" /></label>
        <label>From <input type="date" bind:value={draft.start} /></label>
        <label>To <input type="date" bind:value={draft.end} /></label>
        <label class="wide">Note <input bind:value={draft.note} placeholder="Where you heard about it" /></label>
        <button type="submit" disabled={busy || !draft.call.trim()}>Add</button>
        <p class="muted small">With no dates a call is followed until you remove it.</p>
      </form>
    </details>

    <details class="sources">
      <summary>Sources</summary>
      <ul>
        {#each status.sources as s (s.source)}
          <li>
            <strong>{NAMES[s.source] ?? s.source}</strong>: {sourceStateLabel(s.state)}{s.message ? ` — ${s.message}` : ""}{#if s.last}<span class="muted"> · {since(s.last)}</span>{/if}
          </li>
        {/each}
      </ul>
      <div class="toggles">
        <label class="check"><input type="checkbox" checked={status.settings.ng3k} disabled={busy} onchange={(e) => void setSettings({ ng3k: e.currentTarget.checked })} /> NG3K announcements</label>
        <label class="check"><input type="checkbox" checked={status.settings.clublog} disabled={busy} onchange={(e) => void setSettings({ clublog: e.currentTarget.checked })} /> Club Log</label>
        <label class="check"><input type="checkbox" checked={status.settings.pskreporter} disabled={busy} onchange={(e) => void setSettings({ pskreporter: e.currentTarget.checked })} /> PSK Reporter</label>
        <label class="check"><input type="checkbox" checked={status.settings.rbn} disabled={busy} onchange={(e) => void setSettings({ rbn: e.currentTarget.checked })} /> Reverse Beacon Network</label>
        <button type="button" disabled={busy} onclick={() => void app.api.refreshDxped()}>Fetch the lists now</button>
        <button type="button" disabled={busy} onclick={() => void setSettings({ enabled: false })}>Switch off</button>
      </div>
      <p class="muted small">
        Cluster spots come from the DX Cluster tab's connection, and "heard here" from WSJT-X or WS when they are running.
      </p>
    </details>
    <p class="muted credit-line">{status.credit}</p>
  {/if}
</section>

<style>
  .dxped .summary { font-size: 13px; }
  .filters { display: flex; flex-wrap: wrap; gap: 6px 14px; margin-bottom: 10px; }
  .seg { display: flex; flex-wrap: wrap; gap: 4px; }
  .seg .chip { cursor: pointer; }
  .rows td { vertical-align: top; }
  .rows tr.here { box-shadow: inset 3px 0 0 var(--accent); }
  .call { font-size: 14px; }
  .small { font-size: 12px; }
  .num { text-align: right; white-space: nowrap; padding-right: 12px; }
  .comment { max-width: 14ch; margin-left: auto; white-space: normal; overflow-wrap: anywhere; font-family: inherit; }
  .rows th, .dir th { text-align: left; }
  .rows th.num { text-align: right; }
  .band-swatch { display: inline-block; width: 9px; height: 9px; border-radius: 2px; margin-right: 4px; vertical-align: baseline; }
  .conts { display: flex; flex-wrap: wrap; gap: 4px; list-style: none; padding: 0; margin: 0 0 2px; }
  .conts li { border: 1px solid var(--line); border-radius: 999px; padding: 0 7px; font-size: 12px; }
  .conts .count { font-variant-numeric: tabular-nums; color: var(--muted); }
  .heard-here { font-weight: 600; }
  .chance { white-space: nowrap; }
  .meter { display: inline-block; width: 48px; height: 6px; border-radius: 3px; background: var(--panel-2); border: 1px solid var(--line); vertical-align: middle; margin-right: 4px; overflow: hidden; }
  .meter span { display: block; height: 100%; background: var(--muted); }
  .chance.good .meter span { background: var(--ok); }
  .chance.fair .meter span { background: var(--warn, var(--accent)); }
  .chance.poor .meter span, .chance.closed .meter span { background: var(--bad); }
  .actions { white-space: nowrap; }
  .actions a { margin-left: 6px; font-size: 12.5px; }
  .quiet { margin: 8px 0; font-size: 13px; }
  .dir, .sources { margin-top: 12px; }
  .dir summary, .sources summary { cursor: pointer; font-weight: 600; }
  .hidden-row { opacity: 0.6; }
  .notes { max-width: 40ch; }
  .add { display: flex; flex-wrap: wrap; gap: 6px 10px; align-items: end; margin-top: 10px; }
  .add h3 { width: 100%; margin: 0; }
  .add label { display: flex; flex-direction: column; font-size: 12.5px; gap: 2px; }
  .add .wide { flex: 1; min-width: 18ch; }
  .add p { width: 100%; margin: 0; }
  .toggles { display: flex; flex-wrap: wrap; gap: 6px 14px; align-items: center; margin: 6px 0; }
  .off-card { max-width: 70ch; }
  .sr-only { position: absolute; width: 1px; height: 1px; overflow: hidden; clip: rect(0 0 0 0); white-space: nowrap; }
</style>
