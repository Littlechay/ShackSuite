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
    type WsjtxDecode,
    type LatLon,
    type LoggedStation,
    type MapPoint,
    type MercatorView,
    type PskReport,
    type PskReporterStatus,
    type Spot,
    type AwardMap,
    type GlobalFeedStatus,
    type HeatCell,
    type PathSource,
    type PropPath,
    type PropSettings,
    type SeasonPoint,
    COMMON_BANDS,
    PROP_BANDS,
    heatAt,
    pathHeat,
    seasonHeat,
  } from "@shacksuite/ui";
  import { app } from "./state.svelte";
  import StopTx from "./StopTx.svelte";
  import {
    mapPrefs,
    PROP_MINUTES,
    PSK_MINUTES,
    type MapLayers,
    type MapSources,
    type PropMode,
    type ShadeKind,
  } from "./map/prefs.svelte";
  import WorldMap, { type Shading } from "./map/WorldMap.svelte";
  import { batched } from "./batch";
  import MapKey from "./map/MapKey.svelte";
  import DropMenu from "./DropMenu.svelte";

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
  /** Bumped when a box over the map moves or changes size, so labels are redrawn clear of it. */
  let overlayVersion = $state(0);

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
  // The same place the operating panel uses, so the two distances agree.
  // Kept as the same object while it doesn't move, so the map isn't redrawn for nothing.
  let lastWorking: { call: string; lat: number; lon: number; approximate: boolean } | null = null;
  const working = $derived.by(() => {
    const call = app.working?.toUpperCase();
    const at = app.workingPlace;
    const next = call && at ? { call, lat: at.lat, lon: at.lon, approximate: at.by === "dxcc" } : null;
    const same =
      next && lastWorking && next.call === lastWorking.call && next.lat === lastWorking.lat && next.lon === lastWorking.lon && next.approximate === lastWorking.approximate;
    if (!same) lastWorking = next;
    return lastWorking;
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
    // A period's decodes arrive together: take them in one go, so the map redraws once.
    const heardBatch = batched<WsjtxDecode>((list) => {
      const next = new Map(heard);
      let changed = false;
      for (const decode of list) changed = rememberHeard(next, decode) || changed;
      if (changed) heard = next;
    });
    const stop = subscribeEvents(app.serverUrl, {
      onSpot: (spot) => {
        if (spots.some((s) => s.id === spot.id)) return;
        spots = [spot, ...spots].slice(0, MAX_SPOTS);
      },
      onWsjtxDecode: (decode) => heardBatch.push(decode),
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
      heardBatch.stop();
      clearInterval(tick);
    };
  });

  // ------------------------------------------------------------------------------------------
  // Shading: what the log has worked and confirmed

  const SHADES: { id: ShadeKind; label: string; total?: number }[] = [
    { id: "none", label: "Nothing" },
    { id: "dxcc", label: "DXCC entities", total: 340 },
    { id: "cq", label: "CQ zones", total: 40 },
    { id: "itu", label: "ITU zones", total: 90 },
    { id: "regions", label: "US states, VE, VK, JA" },
    { id: "squares", label: "Grid squares" },
    { id: "islands", label: "IOTA islands" },
  ];
  /** Modes to shade by: the DXCC mode groups first, then the common modes. */
  const SHADE_MODES: { value: string; label: string }[] = [
    { value: "", label: "All modes" },
    { value: "cw", label: "CW" },
    { value: "phone", label: "Phone" },
    { value: "digital", label: "Digital" },
    ...["FT8", "FT4", "RTTY", "PSK31", "JT65"].map((m) => ({ value: m, label: m })),
  ];

  let awardMap = $state.raw<AwardMap | null>(null);
  let hoverArea = $state<string | null>(null);

  $effect(() => {
    void app.logVersion;
    const { kind, band, mode } = mapPrefs.shade;
    if (!app.connected || kind === "none") return;
    const api = app.api;
    untrack(() => {
      api
        .getAwardMap(band, mode)
        .then((m) => {
          if (api === app.api) awardMap = m;
        })
        .catch(failed);
    });
  });

  const shading = $derived.by((): Shading | null => {
    const kind = mapPrefs.shade.kind;
    if (kind === "none" || !awardMap) return null;
    const sets = {
      dxcc: awardMap.entities,
      cq: awardMap.cq_zones,
      itu: awardMap.itu_zones,
      regions: awardMap.regions,
      squares: awardMap.squares,
      islands: { worked: awardMap.islands.map((i) => i.reference), confirmed: awardMap.islands.filter((i) => i.confirmed).map((i) => i.reference) },
    }[kind];
    return {
      kind,
      worked: new Set(sets.worked),
      confirmed: new Set(sets.confirmed),
      subWorked: kind === "squares" ? new Set(awardMap.subsquares.worked) : undefined,
      subConfirmed: kind === "squares" ? new Set(awardMap.subsquares.confirmed) : undefined,
      islands: kind === "islands" ? awardMap.islands : undefined,
    };
  });

  const shadeInfo = $derived(SHADES.find((s) => s.id === mapPrefs.shade.kind));
  /** "DXCC entities on 20m CW", for the key. */
  const shadeTitle = $derived.by(() => {
    const { band, mode } = mapPrefs.shade;
    const modeLabel = SHADE_MODES.find((m) => m.value === mode)?.label ?? mode;
    const on = [band, mode ? modeLabel : ""].filter(Boolean).join(" ");
    return `${shadeInfo?.label ?? ""}${on ? ` on ${on}` : ""}`;
  });

  // ------------------------------------------------------------------------------------------
  // Propagation: who is hearing whom now, or where the log worked at this hour and season

  const PROP_MODES: { id: PropMode; label: string }[] = [
    { id: "off", label: "Off" },
    { id: "live", label: "Live reports" },
    { id: "log", label: "From my log" },
  ];
  const PROP_SOURCES: { id: PathSource; label: string; title: string }[] = [
    { id: "cluster", label: "Cluster", title: "DX cluster spots: the spotter heard the DX station" },
    { id: "wsjtx", label: "WSJT-X", title: "Stations you decoded, and QSOs you can see between other stations" },
    {
      id: "pskreporter",
      label: "PSK Reporter",
      title: "Stations that heard you, and with the worldwide feed on, everyone heard on the chosen bands",
    },
  ];
  /** Most links drawn at once, freshest first: beyond this they hide the map. */
  const MAX_LINKS = 600;
  /** How often the live layer is refreshed. */
  const PROP_POLL_MS = 20_000;
  /** How often the log layer is worked out again (the hour moves on). */
  const SEASON_POLL_MS = 10 * 60_000;

  let propPaths = $state.raw<PropPath[]>([]);
  let seasonPoints = $state.raw<SeasonPoint[]>([]);
  let feed = $state<GlobalFeedStatus | null>(null);
  let propSettings = $state<PropSettings | null>(null);
  let feedSwitching = $state(false);
  let hoverHeat = $state<HeatCell[]>([]);

  const propOn = $derived(mapPrefs.prop.mode !== "off");

  function toggleBand(band: string) {
    const bands = mapPrefs.prop.bands.includes(band)
      ? mapPrefs.prop.bands.filter((b) => b !== band)
      : [...mapPrefs.prop.bands, band];
    mapPrefs.setProp({ bands: PROP_BANDS.filter((b) => bands.includes(b)) });
    if (propSettings?.global) void putFeed(true);
  }
  function toggleSource(source: PathSource) {
    const sources = mapPrefs.prop.sources.includes(source)
      ? mapPrefs.prop.sources.filter((s) => s !== source)
      : [...mapPrefs.prop.sources, source];
    mapPrefs.setProp({ sources: sources.length === PROP_SOURCES.length ? [] : sources });
  }
  /** "2 sources · 1 layer", for the Show menu's button. */
  const showSummary = $derived.by(() => {
    const n = SOURCES.filter((src) => mapPrefs.sources[src.id]).length;
    const l = LAYERS.filter((layer) => mapPrefs.layers[layer.id]).length;
    return `${n === 0 ? "nothing" : `${n} source${n === 1 ? "" : "s"}`} · ${l} layer${l === 1 ? "" : "s"}`;
  });

  /** A band is shown when it is chosen, or when none are (which means all). */
  const bandShown = (band: string) => mapPrefs.prop.bands.length === 0 || mapPrefs.prop.bands.includes(band);

  /** "All sources", or the ones chosen. */
  const sourcesLabel = $derived(
    mapPrefs.prop.sources.length === 0
      ? "All sources"
      : mapPrefs.prop.sources.length === 1
        ? (PROP_SOURCES.find((s) => s.id === mapPrefs.prop.sources[0])?.label ?? "1 source")
        : `${mapPrefs.prop.sources.length} sources`,
  );
  const rate = (n: number) => (n >= 1000 ? `${(n / 1000).toFixed(1)}k/min` : `${n}/min`);

  /** A source is shown when it is chosen, or when none are (which means all). */
  const sourceOn = (source: PathSource) => mapPrefs.prop.sources.length === 0 || mapPrefs.prop.sources.includes(source);

  /** The worldwide feed follows the bands chosen here, or every band when none are. */
  async function putFeed(global: boolean) {
    feedSwitching = true;
    try {
      const bands = mapPrefs.prop.bands.length ? [...mapPrefs.prop.bands] : [...PROP_BANDS];
      propSettings = await app.api.putPropSettings({ global, global_bands: bands });
      feed = await app.api.getPropStatus();
    } catch (e) {
      failed(e);
    } finally {
      feedSwitching = false;
    }
  }

  async function loadPaths() {
    const api = app.api;
    try {
      const { bands, minutes, sources } = mapPrefs.prop;
      const [list, status] = await Promise.all([api.getPropPaths({ bands, minutes, sources }), api.getPropStatus()]);
      if (api !== app.api) return;
      propPaths = list;
      feed = status;
    } catch (e) {
      failed(e);
    }
  }

  async function loadSeason() {
    const api = app.api;
    try {
      const list = await api.getPropSeason(mapPrefs.prop.bands);
      if (api === app.api) seasonPoints = list;
    } catch (e) {
      failed(e);
    }
  }

  $effect(() => {
    if (!app.connected || !propOn) return;
    const api = app.api;
    untrack(() => {
      api
        .getPropSettings()
        .then((s) => {
          if (api === app.api) propSettings = s;
        })
        .catch(failed);
    });
  });
  $effect(() => {
    const { mode, bands, minutes, sources } = mapPrefs.prop;
    void [bands, minutes, sources];
    if (!app.connected || mode !== "live") return;
    untrack(() => void loadPaths());
    const timer = setInterval(() => void loadPaths(), PROP_POLL_MS);
    return () => clearInterval(timer);
  });
  $effect(() => {
    void [app.logVersion, mapPrefs.prop.bands];
    if (!app.connected || mapPrefs.prop.mode !== "log") return;
    untrack(() => void loadSeason());
    const timer = setInterval(() => void loadSeason(), SEASON_POLL_MS);
    return () => clearInterval(timer);
  });

  const heat = $derived.by(() => {
    if (mapPrefs.prop.mode === "live") return pathHeat(propPaths, mapPrefs.prop.minutes, MAX_LINKS);
    if (mapPrefs.prop.mode === "log") return seasonHeat(seasonPoints, home);
    return null;
  });

  /** Paths (or worked squares) per band, for the key, long to short. */
  const propCounts = $derived.by(() => {
    const counts = new Map<string, number>();
    if (mapPrefs.prop.mode === "live") for (const p of propPaths) counts.set(p.band, (counts.get(p.band) ?? 0) + 1);
    if (mapPrefs.prop.mode === "log") for (const p of seasonPoints) counts.set(p.band, (counts.get(p.band) ?? 0) + p.qsos);
    return PROP_BANDS.filter((b) => counts.has(b)).map((band) => ({ band, count: counts.get(band) ?? 0 }));
  });
  const linkCount = $derived(heat?.links.length ?? 0);
  const qsoLinks = $derived(heat?.links.some((l) => l.qso) ?? false);
  const hoverBands = $derived(heatAt(hoverHeat));

  const windowLabel = (m: number) => (m < 60 ? `${m} min` : `${m / 60} h`);
  const signed = (db: number) => `${db > 0 ? "+" : ""}${db} dB`;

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

<section class="panel map-panel" class:side-controls={mapPrefs.controls === "side"}>
  <div class="panel-head map-toolbar">
    <h2>World map</h2>
    <DropMenu title="What is plotted on the map, and its layers" ariaLabel="Show on the map">
      {#snippet label()}
        <span class="show-label">Show</span>
        <span class="show-shapes" aria-hidden="true">
          {#each SOURCES.filter((src) => mapPrefs.sources[src.id]) as source (source.id)}<span class="shape {source.shape}"></span>{/each}
        </span>
        <span class="muted">{showSummary}</span>
      {/snippet}
      <span class="menu-head">Plot</span>
      {#each SOURCES as source (source.id)}
        <label class="check" title={source.title}>
          <input type="checkbox" checked={mapPrefs.sources[source.id]} onchange={() => mapPrefs.toggleSource(source.id)} />
          <span class="shape {source.shape}" aria-hidden="true"></span>
          {source.label}
          {#if mapPrefs.sources[source.id]}<span class="count muted">{counts[source.id]}</span>{/if}
        </label>
        {#if source.id === "pskreporter" && mapPrefs.sources.pskreporter}
          <div class="psk-controls menu-indent" role="group" aria-label="PSK Reporter">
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
      {/each}
      <hr />
      <span class="menu-head">Layers</span>
      {#each LAYERS as layer (layer.id)}
        <label class="check" title={layer.title}>
          <input type="checkbox" checked={mapPrefs.layers[layer.id]} onchange={() => mapPrefs.toggle(layer.id)} />
          {layer.label}
        </label>
      {/each}
    </DropMenu>
    <div class="shade-controls" role="group" aria-label="Shading">
      <label>
        Shade
        <select
          value={mapPrefs.shade.kind}
          onchange={(e) => mapPrefs.setShade({ kind: e.currentTarget.value as ShadeKind })}
          title="Shade what the log has worked (hatched) and confirmed (solid)"
        >
          {#each SHADES as s (s.id)}<option value={s.id}>{s.label}</option>{/each}
        </select>
      </label>
      {#if mapPrefs.shade.kind !== "none"}
        <label>
          <span class="visually-hidden">Shade by band</span>
          <select
            value={mapPrefs.shade.band}
            onchange={(e) => mapPrefs.setShade({ band: e.currentTarget.value })}
            title="Count QSOs on one band, or all"
          >
            <option value="">All bands</option>
            {#each COMMON_BANDS as b (b)}<option value={b}>{b}</option>{/each}
          </select>
        </label>
        <label>
          <span class="visually-hidden">Shade by mode</span>
          <select
            value={mapPrefs.shade.mode}
            onchange={(e) => mapPrefs.setShade({ mode: e.currentTarget.value })}
            title="Count QSOs in one mode or mode group, or all"
          >
            {#each SHADE_MODES as m (m.value)}<option value={m.value}>{m.label}</option>{/each}
          </select>
        </label>
      {/if}
    </div>
    <div class="prop-controls" role="group" aria-label="Propagation">
      <label>
        Propagation
        <select
          value={mapPrefs.prop.mode}
          onchange={(e) => mapPrefs.setProp({ mode: e.currentTarget.value as PropMode })}
          title="Glow where stations are hearing each other now, by band; or where your log worked at this hour and time of year"
        >
          {#each PROP_MODES as m (m.id)}<option value={m.id}>{m.label}</option>{/each}
        </select>
      </label>
      {#if propOn}
        <div class="band-strip" role="group" aria-label="Propagation bands">
          <button
            class="all"
            class:on={mapPrefs.prop.bands.length === 0}
            aria-pressed={mapPrefs.prop.bands.length === 0}
            title="Every band"
            onclick={() => {
              mapPrefs.setProp({ bands: [] });
              if (propSettings?.global) void putFeed(true);
            }}>All</button
          >
          {#each PROP_BANDS as band (band)}
            {@const shown = bandShown(band)}
            <button
              class:on={shown}
              aria-pressed={mapPrefs.prop.bands.includes(band)}
              aria-label={band}
              title="{band}: {shown ? 'shown' : 'hidden'}. Click to {mapPrefs.prop.bands.length === 0
                ? 'show only this band'
                : mapPrefs.prop.bands.includes(band)
                  ? 'hide it'
                  : 'add it'}."
              style="--band: var(--band-{band}); --ink: var(--band-ink-{band})"
              onclick={() => toggleBand(band)}>{band.replace("m", "")}</button
            >
          {/each}
        </div>
      {/if}
      {#if mapPrefs.prop.mode === "live"}
        <label>
          <span class="visually-hidden">Propagation time window</span>
          <select
            class="compact"
            value={mapPrefs.prop.minutes}
            onchange={(e) => mapPrefs.setProp({ minutes: Number(e.currentTarget.value) })}
            title="How far back reports count. Older reports fade."
          >
            {#each PROP_MINUTES as m (m)}<option value={m}>{windowLabel(m)}</option>{/each}
          </select>
        </label>
        <DropMenu title="Where reports come from, and PSK Reporter's worldwide feed" ariaLabel="Propagation sources">
          {#snippet label()}
            {sourcesLabel}{#if propSettings?.global}<span class="feed-tag" class:wait={feed?.state !== "connected"}
                >{feed?.state === "connected" ? `World ${rate(feed.per_minute)}` : "World…"}</span
              >{/if}
          {/snippet}
            {#each PROP_SOURCES as source (source.id)}
              <label class="check" title={source.title}>
                <input type="checkbox" checked={sourceOn(source.id)} onchange={() => toggleSource(source.id)} />
                {source.label}
              </label>
            {/each}
            <hr />
            <label
              class="check"
              title="Follow everything PSK Reporter hears worldwide on the chosen bands (every band if All is chosen). Uses more network and memory on the server."
            >
              <input
                type="checkbox"
                checked={propSettings?.global ?? false}
                disabled={feedSwitching || !propSettings}
                onchange={() => void putFeed(!propSettings?.global)}
              />
              Worldwide feed
            </label>
            {#if propSettings?.global && feed}
              <span class="muted small">
                {feed.state === "connected" ? `${feed.per_minute.toLocaleString()} reports a minute` : feed.state}
              </span>
            {/if}
        </DropMenu>
      {/if}
    </div>
    <div class="head-actions">
      <button
        class="icon"
        onclick={recentre}
        disabled={atDefault}
        title="Re-centre: back to the default centre (Home key)"
        aria-label="Re-centre"
      >
        <svg viewBox="0 0 16 16" aria-hidden="true"
          ><circle cx="8" cy="8" r="4.5" /><path d="M8 1v3M8 12v3M1 8h3M12 8h3" /><circle cx="8" cy="8" r="1" class="fill" /></svg
        >
      </button>
      <button
        class="icon"
        onclick={makeDefault}
        title="Set default: open the map centred here ({formatLongitude(view.centreLon)}) from now on. Settings can switch back to your station's longitude."
        aria-label="Set default centre"
      >
        <svg viewBox="0 0 16 16" aria-hidden="true"
          ><path d="M8 15s4.5-4.6 4.5-8.2A4.5 4.5 0 0 0 3.5 6.8C3.5 10.4 8 15 8 15z" /><circle cx="8" cy="6.8" r="1.6" /></svg
        >
      </button>
      <button
        class="icon"
        onclick={() => mapPrefs.setControls(mapPrefs.controls === "side" ? "top" : "side")}
        title={mapPrefs.controls === "side"
          ? "Controls on top: put these controls back above the map"
          : "Controls at side: put these controls down the side, leaving more height for the map"}
        aria-label={mapPrefs.controls === "side" ? "Controls on top" : "Controls at side"}
      >
        {#if mapPrefs.controls === "side"}
          <svg viewBox="0 0 16 16" aria-hidden="true"><rect x="1.5" y="2.5" width="13" height="11" rx="1.5" /><path d="M1.5 6h13" /></svg>
        {:else}
          <svg viewBox="0 0 16 16" aria-hidden="true"><rect x="1.5" y="2.5" width="13" height="11" rx="1.5" /><path d="M6 2.5v11" /></svg>
        {/if}
      </button>
    </div>
  </div>

  <div class="map-main">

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
  {#if mapPrefs.prop.mode === "live" && propSettings?.global && feed && feed.state === "retrying" && app.connected}
    <p class="banner warn">Can't reach PSK Reporter's worldwide feed ({feed.message ?? "no reason given"}). Trying again shortly.</p>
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
      {overlayVersion}
      shade={shading}
      bind:hoverArea
      {heat}
      bind:hoverHeat
    />

    {#if app.working}
      <div class="map-working" aria-live="polite" data-map-overlay>
        Working <strong class="mono">{app.working}</strong>
        {#if workingPath}
          <span class="mono" title={working?.approximate ? "To the middle of its country" : "To its locator"}
            >{working?.approximate ? "≈" : ""}{km(workingPath.shortKm)} {deg(workingPath.shortBearing)}</span
          >
        {:else if !working}
          <span class="muted">(position not known)</span>
        {/if}
        <StopTx compact />
      </div>
    {/if}

    <div class="map-readout" aria-live="off" data-map-overlay>
      {#if readout}
        {#if hoverPoint}
          <span class="mono point-call">{hoverPoint.call}</span>
          <span>{hoverPoint.detail}</span>
          {#if hoverPoint.approximate}<span class="muted">(placed by country)</span>{/if}
          {#if hoverPoint.source === "wsjtx"}<span class="muted">Click to call</span>{/if}
        {:else}
          <span class="mono locator">{readout.locator}</span>
          <span class="mono">{formatLatLon(readout.at)}</span>
          {#if hoverArea}<span class="shade-readout">{hoverArea}</span>{/if}
          {#if hoverBands.length}
            <span class="heat-readout" title={mapPrefs.prop.mode === "log" ? "QSOs here at this hour and season" : "Reports here, and the best signal"}>
              {#each hoverBands as b (b.band)}
                <span class="heat-band"
                  ><span class="band-dot" style="--band: var(--band-{b.band})" aria-hidden="true"></span>{b.band}
                  {b.count}{#if b.best !== null}&nbsp;<span class="mono">({signed(b.best)})</span>{/if}</span
                >
              {/each}
            </span>
          {/if}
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

    {#if points.length > 0 || unplaced > 0 || working || calling.length > 0 || shading || propOn}
      <MapKey onmoved={() => (overlayVersion += 1)}>
        {#if shading && awardMap}
          <li class="shade-head">{shadeTitle}</li>
          <li>
            <span class="swatch shade confirmed" class:dot={mapPrefs.shade.kind === "islands"}></span>Confirmed: {shading.confirmed.size}{#if shadeInfo?.total}&nbsp;of {shadeInfo.total}{/if}
          </li>
          <li>
            <span class="swatch shade worked" class:dot={mapPrefs.shade.kind === "islands"}></span>Worked, not confirmed: {shading.worked.size - shading.confirmed.size}
          </li>
          {#if mapPrefs.shade.kind === "squares" && awardMap.subsquares.worked.length > 0}
            <li class="muted">Six-character squares: {awardMap.subsquares.worked.length} worked (shown zoomed in)</li>
          {/if}
          {#if mapPrefs.shade.kind === "islands"}
            <li class="muted">Placed where each was worked</li>
          {/if}
          <li class="shade-gap" aria-hidden="true"></li>
        {/if}
        {#if propOn}
          <li class="shade-head">
            {mapPrefs.prop.mode === "live"
              ? `Heard in the last ${windowLabel(mapPrefs.prop.minutes)}`
              : "Worked at this hour and season"}
          </li>
          {#each propCounts as b (b.band)}
            <li>
              <span class="swatch band" style="--band: var(--band-{b.band})"></span>{b.band}:
              {b.count.toLocaleString()} {mapPrefs.prop.mode === "live" ? (b.count === 1 ? "path" : "paths") : b.count === 1 ? "QSO" : "QSOs"}
            </li>
          {:else}
            <li class="muted">
              {mapPrefs.prop.mode === "live" ? "Nothing reported yet" : "No QSOs at this hour and season in past years"}
            </li>
          {/each}
          {#if mapPrefs.prop.mode === "live"}
            <li class="muted">Brighter: stronger and more recent</li>
            {#if linkCount > 0}<li><span class="swatch prop-link"></span>Line: heard in the last 3 minutes</li>{/if}
            {#if qsoLinks}<li><span class="swatch prop-link qso"></span>Outlined line: in QSO</li>{/if}
            {#if propSettings?.global}
              <li class="muted">
                Worldwide feed: {feed?.state === "connected" ? `${feed.per_minute} reports a minute` : (feed?.state ?? "starting")}
              </li>
              <li class="credit">Worldwide reports from PSK Reporter, by Philip Gladstone</li>
            {/if}
          {:else}
            <li class="muted">Within an hour of now, a month either side of today, any year</li>
          {/if}
          <li class="shade-gap" aria-hidden="true"></li>
        {/if}
        {#if mapPrefs.sources.cluster || mapPrefs.sources.wsjtx}
          <li><span class="swatch tier tier-dxcc"></span>New country (largest)</li>
          <li><span class="swatch tier tier-dxcc-unconfirmed"></span>Unconfirmed country</li>
          <li><span class="swatch tier tier-slot"></span>New band or mode</li>
          <li><span class="swatch tier tier-award"></span>New for an award</li>
          <li><span class="swatch tier tier-new-call"></span>New call</li>
          <li><span class="swatch tier tier-worked"></span>Worked or confirmed (smallest)</li>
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
      </MapKey>
    {/if}
  </div>
  </div>
</section>
