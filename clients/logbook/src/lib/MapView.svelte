<script lang="ts">
  import { onMount, untrack } from "svelte";
  import {
    formatLatLon,
    formatLongitude,
    heardPoint,
    latLonToLocator,
    locatorToLatLon,
    loggedPoint,
    pathBetween,
    pskPoints,
    pskReceiverCount,
    byBand,
    rememberHeard,
    spotPoint,
    subscribeEvents,
    subsolarPoint,
    viewCentredOn,
    type HeardEntry,
    type LatLon,
    type LoggedStation,
    type MapPoint,
    type MercatorView,
    type PskReport,
    type PskReporterStatus,
    type Spot,
  } from "@shacksuite/ui";
  import { app } from "./state.svelte";
  import { mapPrefs, PSK_MINUTES, type MapLayers, type MapSources } from "./map/prefs.svelte";
  import WorldMap from "./map/WorldMap.svelte";

  /** Spots older than this drop off the map. */
  const SPOT_MINUTES = 30;
  const MAX_SPOTS = 500;
  /** Stations WSJT-X hasn't heard for this long drop off the map. */
  const HEARD_MINUTES = 15;
  /** Most stations from the log drawn at once (most recently worked first). */
  const MAX_LOGGED = 5000;

  const SOURCES: { id: keyof MapSources; label: string; title: string; shape: string }[] = [
    {
      id: "cluster",
      label: "Cluster spots",
      title: `DX cluster spots from the last ${SPOT_MINUTES} minutes`,
      shape: "circle",
    },
    {
      id: "wsjtx",
      label: "WSJT-X",
      title: `Every station WSJT-X has decoded in the last ${HEARD_MINUTES} minutes, at any point in its exchange`,
      shape: "diamond",
    },
    { id: "log", label: "Log", title: "Every station in the log", shape: "square" },
    {
      id: "pskreporter",
      label: "PSK Reporter",
      title: "Stations that have reported hearing your signal to PSK Reporter",
      shape: "triangle",
    },
  ];
  /** The server keeps PSK Reporter reports this long; the map shows up to this. */
  const PSK_KEEP_MINUTES = 120;

  const LAYERS: { id: keyof MapLayers; label: string; title: string }[] = [
    { id: "greyline", label: "Greyline", title: "Night, twilight and the day/night terminator" },
    { id: "grid", label: "Grid squares", title: "Maidenhead locator fields, and squares when zoomed in" },
    { id: "rings", label: "Distance rings", title: "2,500, 5,000, 10,000 and 15,000 km from your station" },
    { id: "paths", label: "Paths", title: "Great-circle paths from your station to spots and stations heard" },
  ];

  const home = $derived.by<LatLon | null>(() => {
    const grid = app.station?.grid_square;
    return grid ? locatorToLatLon(grid) : null;
  });

  /** The longitude the map opens on: the station's, or the one saved as the default. */
  const defaultLon = $derived(mapPrefs.centre.kind === "longitude" ? mapPrefs.centre.lon : (home?.lon ?? 0));

  let view = $state<MercatorView>(viewCentredOn({ lat: 0, lon: 0 }));
  let hover = $state<LatLon | null>(null);
  let hoverPoint = $state<MapPoint | null>(null);
  let now = $state(new Date());

  let spots = $state<Spot[]>([]);
  /** Stations WSJT-X has heard, by callsign. Replaced (not mutated) so the map redraws. */
  let heard = $state<Map<string, HeardEntry>>(new Map());
  let logged = $state<LoggedStation[]>([]);
  let reports = $state<PskReport[]>([]);
  let psk = $state<PskReporterStatus | null>(null);
  let pskSwitching = $state(false);
  let loggedTotal = $state(0);
  let loadError = $state<string | null>(null);

  function recentre() {
    view = viewCentredOn({ lat: 0, lon: defaultLon });
  }

  // Centre on the default when the map opens, and again if the default itself changes (the
  // station's grid square arrives from the server, or a new default is chosen). Dragging
  // doesn't change the default, so it doesn't snap back.
  $effect(() => {
    void defaultLon;
    untrack(recentre);
  });

  const atDefault = $derived(Math.abs(view.centreLon - defaultLon) < 0.5 && view.zoom < 1.01);

  function makeDefault() {
    mapPrefs.setCentre({ kind: "longitude", lon: Math.round(view.centreLon * 10) / 10 });
  }

  // ------------------------------------------------------------------------------------------
  // What is plotted

  const clusterPoints = $derived(spots.map(spotPoint).filter((p): p is MapPoint => p !== null));
  /** The station's own callsign without any /P or prefix, to leave it off the heard list:
   *  WSJT-X decodes the other station's replies, which name us too. */
  const ownCall = $derived(baseCall(app.station?.callsign ?? ""));
  function baseCall(call: string): string {
    const parts = call.toUpperCase().split("/");
    return parts.reduce((a, b) => (b.length > a.length ? b : a), "");
  }
  const heardPoints = $derived(
    [...heard.values()]
      .filter((e) => baseCall(e.heard.call) !== ownCall)
      .map(heardPoint)
      .filter((p): p is MapPoint => p !== null),
  );
  const logPoints = $derived(logged.map(loggedPoint).filter((p): p is MapPoint => p !== null));

  /** Reports within the chosen time, as seconds since 1970 (moves with the minute tick). */
  const pskFilter = $derived({
    band: mapPrefs.psk.band,
    since: Math.floor(now.getTime() / 1000) - mapPrefs.psk.minutes * 60,
  });
  const reportPoints = $derived(pskPoints(reports, pskFilter));
  /** Bands with reports, for the band list (and the chosen band, even with none). */
  const pskBands = $derived(
    [...new Set([...reports.map((r) => r.band).filter((b): b is string => !!b), mapPrefs.psk.band].filter(Boolean))].sort(
      byBand,
    ),
  );

  /** Only the latest spot of each station is drawn: older ones repeat it. */
  const latestSpots = $derived.by(() => {
    const seen = new Set<string>();
    return clusterPoints.filter((p) => !seen.has(p.call) && seen.add(p.call));
  });

  const points = $derived([
    ...(mapPrefs.sources.log ? logPoints : []),
    ...(mapPrefs.sources.cluster ? latestSpots : []),
    ...(mapPrefs.sources.pskreporter ? reportPoints : []),
    ...(mapPrefs.sources.wsjtx ? heardPoints : []),
  ]);

  const counts = $derived<Record<keyof MapSources, string>>({
    cluster: `${latestSpots.length}`,
    wsjtx: `${heardPoints.length}`,
    log: loggedTotal > logged.length ? `${logPoints.length} of ${loggedTotal}` : `${logPoints.length}`,
    pskreporter: `${reportPoints.length}`,
  });

  /** Plotted things that couldn't be placed: no locator and no DXCC data. */
  const unplaced = $derived(
    (mapPrefs.sources.cluster ? spots.length - clusterPoints.length : 0) +
      (mapPrefs.sources.wsjtx
        ? [...heard.values()].filter((e) => baseCall(e.heard.call) !== ownCall).length - heardPoints.length
        : 0) +
      (mapPrefs.sources.log ? logged.length - logPoints.length : 0) +
      (mapPrefs.sources.pskreporter ? pskReceiverCount(reports, pskFilter) - reportPoints.length : 0),
  );
  const anyApproximate = $derived(points.some((p) => p.approximate));

  // The station being worked in WSJT-X, and stations calling us: where they are, from what
  // WSJT-X has heard of them, or the locator WSJT-X has for the DX station.
  const working = $derived.by(() => {
    const call = app.working?.toUpperCase();
    if (!call) return null;
    const known = heard.get(call)?.heard;
    const grid = app.wsjtx?.status?.dx_grid?.trim();
    const at = known?.position ?? (grid ? locatorToLatLon(grid) : null);
    return at ? { call, lat: at.lat, lon: at.lon } : null;
  });
  const workingPath = $derived(working && home ? pathBetween(home, working) : null);
  const calling = $derived(
    app.callers.flatMap((c) => {
      const at = c.position ?? heard.get(c.call)?.heard.position;
      return at ? [{ call: c.call, lat: at.lat, lon: at.lon }] : [];
    }),
  );

  // ------------------------------------------------------------------------------------------
  // Loading

  function fresh(list: Spot[]): Spot[] {
    const cutoff = Date.now() - SPOT_MINUTES * 60_000;
    return list.filter((s) => Date.parse(s.spot_time) >= cutoff);
  }

  function forgetQuiet(stations: Map<string, HeardEntry>): Map<string, HeardEntry> {
    const cutoff = Date.now() - HEARD_MINUTES * 60_000;
    return new Map([...stations].filter(([, e]) => e.at >= cutoff));
  }

  function failed(e: unknown) {
    loadError = e instanceof Error ? e.message : String(e);
  }

  async function loadSpots() {
    const api = app.api;
    try {
      const list = await api.listSpots({ maxAgeMinutes: SPOT_MINUTES, limit: MAX_SPOTS });
      if (api === app.api) spots = list.spots;
    } catch (e) {
      failed(e);
    }
  }

  async function loadHeard() {
    const api = app.api;
    try {
      const decodes = await api.getWsjtxDecodes();
      if (api !== app.api) return;
      // The server keeps the last few hundred decodes, oldest first. Their clock times don't
      // carry a date, so treat them as heard now: they are recent by construction.
      const stations = new Map<string, HeardEntry>();
      for (const d of decodes) rememberHeard(stations, d);
      heard = stations;
    } catch (e) {
      failed(e);
    }
  }

  async function loadLog() {
    const api = app.api;
    try {
      const list = await api.listLoggedStations({ limit: MAX_LOGGED });
      if (api !== app.api) return;
      logged = list.stations;
      loggedTotal = list.total;
    } catch (e) {
      failed(e);
    }
  }

  async function loadReports() {
    const api = app.api;
    try {
      const [status, list] = await Promise.all([api.getPskReporterStatus(), api.getPskReports(PSK_KEEP_MINUTES)]);
      if (api !== app.api) return;
      psk = status;
      reports = list;
    } catch (e) {
      failed(e);
    }
  }

  async function switchPskOn() {
    pskSwitching = true;
    try {
      await app.api.putPskReporterSettings({ enabled: true });
    } catch (e) {
      failed(e);
    } finally {
      pskSwitching = false;
    }
  }

  // Load each source when it is switched on and the server is reachable. Spots and the log
  // are reloaded when the log changes, which changes which spots are needed.
  $effect(() => {
    void app.logVersion;
    if (app.connected && mapPrefs.sources.cluster) untrack(() => void loadSpots());
  });
  // Heard stations are loaded even with the WSJT-X source off: they say where the station
  // being worked, and anyone calling, are.
  $effect(() => {
    if (app.connected) untrack(() => void loadHeard());
  });
  $effect(() => {
    void app.logVersion;
    if (app.connected && mapPrefs.sources.log) untrack(() => void loadLog());
  });
  $effect(() => {
    if (app.connected && mapPrefs.sources.pskreporter) untrack(() => void loadReports());
  });

  onMount(() => {
    const stop = subscribeEvents(app.serverUrl, {
      onSpot: (spot) => {
        if (spots.some((s) => s.id === spot.id)) return;
        spots = [spot, ...spots].slice(0, MAX_SPOTS);
      },
      onWsjtxDecode: (decode) => {
        const next = new Map(heard);
        if (rememberHeard(next, decode)) heard = next;
      },
      onPskStatus: (status) => (psk = status),
      onPskReport: (report) => {
        if (reports.some((r) => r.sequence === report.sequence)) return;
        reports = [report, ...reports];
      },
    });
    // The greyline moves a quarter of a degree a minute; redraw it, and age out spots and
    // stations no longer heard.
    const tick = setInterval(() => {
      now = new Date();
      spots = fresh(spots);
      heard = forgetQuiet(heard);
      const oldest = Date.now() / 1000 - PSK_KEEP_MINUTES * 60;
      if (reports.some((r) => r.unix < oldest)) reports = reports.filter((r) => r.unix >= oldest);
    }, 60_000);
    return () => {
      stop();
      clearInterval(tick);
    };
  });

  // ------------------------------------------------------------------------------------------
  // Readout

  const sun = $derived(subsolarPoint(now));

  const readout = $derived.by(() => {
    const at = hoverPoint ?? hover;
    if (!at) return null;
    const path = home ? pathBetween(home, at) : null;
    return { at, locator: latLonToLocator(at.lat, at.lon, 6), path };
  });

  const km = (n: number) => `${Math.round(n).toLocaleString()} km`;
  const deg = (n: number) => `${String(Math.round(n) % 360).padStart(3, "0")}°`;
</script>

<section class="panel map-panel">
  <div class="panel-head map-toolbar">
    <h2>World map</h2>
    <div class="band-chips" role="group" aria-label="Plot">
      {#each SOURCES as source (source.id)}
        <button
          class="chip source"
          class:on={mapPrefs.sources[source.id]}
          aria-pressed={mapPrefs.sources[source.id]}
          title={source.title}
          onclick={() => mapPrefs.toggleSource(source.id)}
        >
          <span class="shape {source.shape}" aria-hidden="true"></span>
          {source.label}{#if mapPrefs.sources[source.id]}&nbsp;<span class="count">({counts[source.id]})</span>{/if}
        </button>
      {/each}
    </div>
    {#if mapPrefs.sources.pskreporter}
      <div class="psk-controls" role="group" aria-label="PSK Reporter">
        <label>
          <span class="visually-hidden">PSK Reporter band</span>
          <select
            value={mapPrefs.psk.band}
            onchange={(e) => mapPrefs.setPsk({ band: e.currentTarget.value })}
            title="Which band's reports to show"
          >
            <option value="">All bands</option>
            {#each pskBands as band (band)}<option value={band}>{band}</option>{/each}
          </select>
        </label>
        <label>
          <span class="visually-hidden">PSK Reporter time window</span>
          <select
            value={mapPrefs.psk.minutes}
            onchange={(e) => mapPrefs.setPsk({ minutes: Number(e.currentTarget.value) })}
            title="How far back to show reports"
          >
            {#each PSK_MINUTES as m (m)}
              <option value={m}>last {m < 60 ? `${m} min` : `${m / 60} h`}</option>
            {/each}
          </select>
        </label>
      </div>
    {/if}
    <div class="band-chips" role="group" aria-label="Map layers">
      {#each LAYERS as layer (layer.id)}
        <button
          class="chip"
          class:on={mapPrefs.layers[layer.id]}
          aria-pressed={mapPrefs.layers[layer.id]}
          title={layer.title}
          onclick={() => mapPrefs.toggle(layer.id)}>{layer.label}</button
        >
      {/each}
    </div>
    <div class="head-actions">
      <span class="muted centre-note" title="Longitude at the centre of the map">
        Centre {formatLongitude(view.centreLon)}
      </span>
      <button onclick={recentre} disabled={atDefault} title="Back to the default centre (Home key)">Re-centre</button>
      <button
        onclick={makeDefault}
        title="Open the map centred here from now on. Settings can switch back to your station's longitude."
      >
        Make default
      </button>
    </div>
  </div>

  {#if !home && app.connected}
    <p class="banner warn">
      Add your grid square in <button class="link" onclick={() => (app.tab = "settings")}>Settings</button> to put
      your station on the map and measure paths from it.
    </p>
  {/if}
  {#if mapPrefs.sources.pskreporter && psk && app.connected}
    {#if psk.state === "off"}
      <p class="banner warn">
        PSK Reporter is switched off, so nothing is coming in.
        <button class="link" onclick={() => void switchPskOn()} disabled={pskSwitching}>Switch it on</button>
        to follow reports of your signal ({app.station?.callsign || "your station callsign"}).
      </p>
    {:else if psk.state === "no_callsign"}
      <p class="banner warn">
        PSK Reporter needs your callsign: add it in
        <button class="link" onclick={() => (app.tab = "settings")}>Settings</button>.
      </p>
    {:else if psk.state === "retrying"}
      <p class="banner warn">Can't reach PSK Reporter ({psk.message ?? "no reason given"}). Trying again shortly.</p>
    {/if}
  {/if}
  {#if loadError && app.connected}
    <p class="banner error">Couldn't load what to plot: {loadError}</p>
  {/if}

  <div class="map-stage">
    <WorldMap
      bind:view
      bind:hover
      bind:hoverPoint
      layers={mapPrefs.layers}
      {home}
      homeLabel={app.station?.callsign ?? ""}
      {points}
      {now}
      onrecentre={recentre}
      clickable={(p) => p.source === "wsjtx"}
      onpointclick={(p) => void app.callInWsjtx(p.call)}
      {working}
      {calling}
    />

    {#if app.working}
      <div class="map-working" aria-live="polite">
        Working <strong class="mono">{app.working}</strong>
        {#if workingPath}
          <span class="mono">{km(workingPath.shortKm)} {deg(workingPath.shortBearing)}</span>
        {:else if !working}
          <span class="muted">(position not known)</span>
        {/if}
      </div>
    {/if}

    <div class="map-readout" aria-live="off">
      {#if readout}
        {#if hoverPoint}
          <span class="mono point-call">{hoverPoint.call}</span>
          <span>{hoverPoint.detail}</span>
          {#if hoverPoint.approximate}<span class="muted">(placed by country)</span>{/if}
          {#if hoverPoint.source === "wsjtx"}<span class="muted">Click to call</span>{/if}
        {:else}
          <span class="mono locator">{readout.locator}</span>
          <span class="mono">{formatLatLon(readout.at)}</span>
        {/if}
        {#if readout.path}
          <span title="Short path: distance and beam heading">
            SP <span class="mono">{km(readout.path.shortKm)} {deg(readout.path.shortBearing)}</span>
          </span>
          <span title="Long path: distance and beam heading">
            LP <span class="mono">{km(readout.path.longKm)} {deg(readout.path.longBearing)}</span>
          </span>
        {/if}
      {:else}
        <span class="muted">
          Sun overhead at <span class="mono">{formatLatLon(sun, 1)}</span>. Drag to move, scroll to zoom, point at a
          station for details.
        </span>
      {/if}
    </div>

    {#if points.length > 0 || unplaced > 0 || working || calling.length > 0}
      <ul class="map-legend" aria-label="Key">
        {#if mapPrefs.sources.cluster || mapPrefs.sources.wsjtx}
          <li><span class="swatch needed"></span>New entity, band or mode (largest)</li>
          <li><span class="swatch new-call"></span>New call</li>
          <li><span class="swatch worked"></span>Worked (smallest)</li>
        {/if}
        {#if mapPrefs.sources.pskreporter}
          <li><span class="swatch psk shape triangle"></span>Heard you (PSK Reporter): larger is stronger</li>
        {/if}
        {#if mapPrefs.sources.log}
          <li><span class="swatch log-confirmed shape square"></span>Logged, confirmed (solid)</li>
          <li><span class="swatch logged shape square"></span>Logged, not confirmed (hollow)</li>
        {/if}
        {#if calling.length > 0}
          <li><span class="swatch ring"></span>Ring: calling you in WSJT-X</li>
        {/if}
        {#if working}
          <li><span class="swatch working-path"></span>Bold path: the station you are working</li>
        {/if}
        {#if anyApproximate}
          <li><span class="swatch approximate"></span>Dashed ring: placed by country only</li>
        {/if}
        <li>
          <button class="link help-link" onclick={() => app.openHelp("05-map", "reading-the-marks")}>About these marks</button>
        </li>
        {#if mapPrefs.sources.pskreporter && psk}
          <li class="credit">{psk.credit}</li>
        {/if}
        {#if unplaced > 0}
          <li class="unplaced" title="No locator, and no country data to place them by. Load cty.dat on the DX Cluster tab.">
            {unplaced} not placed (no locator or country data)
          </li>
        {/if}
      </ul>
    {/if}
  </div>
</section>
