<script lang="ts">
  import PopOutButton from "./PopOutButton.svelte";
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
    bandChoices,
    stationBands,
    PROP_BANDS,
    heatAt,
    pathHeat,
    seasonHeat,
    auroraAt,
    AURORA_LIKELY,
    type AuroraMap,
    chanceWords,
    compareWithReports,
    currentIonosondes,
    IONOSONDE_MAX_AGE_MIN,
    FORECAST_BANDS,
    gridAt,
    type CoverageMap,
    type DrapMap,
    type Ionosonde,
    type IonosondeSet,
    type MufMap,
    type ReportCheck,
    type BandMode,
    bandForFreq,
    decodeTimeMs,
    logModes,
    modeMatches,
    passesFilter,
    radioBandMode,
    signalForMode,
  } from "@shacksuite/ui";
  import { openExternal, VOACAP_URL } from "./external";
  import { app } from "./state.svelte";
  import { mapPosition, propCard } from "./propCard.svelte";
  import {
    mapPrefs,
    PROP_MINUTES,
    PSK_MINUTES,
    FORECAST_HOURS,
    FORECAST_SIGNALS,
    type ForecastSignal,
    type GridLines,
    type MapLabels,
    type MapLayers,
    type MapSources,
    type PropMode,
    type ShadeKind,
  } from "./map/prefs.svelte";
  import WorldMap, { type Shading } from "./map/WorldMap.svelte";
  import { batched } from "./batch";
  import MapKey from "./map/MapKey.svelte";
  import MapCard from "./map/MapCard.svelte";
  import { heardBand } from "./map/heardBand.svelte";

  /** Spots older than this drop off the map. */
  const SPOT_MINUTES = 30;
  const MAX_SPOTS = 500;
  /** Stations WSJT-X hasn't heard for this long drop off the map. */
  const HEARD_MINUTES = 15;
  /** Most stations from the log drawn at once (most recently worked first). */
  const MAX_LOGGED = 5000;

  const SOURCES: { id: keyof MapSources; label: string; short: string; title: string; shape: string }[] = [
    {
      id: "cluster",
      label: "Cluster spots",
      short: "Cluster",
      title: `DX cluster spots from the last ${SPOT_MINUTES} minutes`,
      shape: "circle",
    },
    {
      id: "wsjtx",
      label: "WSJT-X",
      short: "WSJT-X",
      title: `Every station WSJT-X has decoded in the last ${HEARD_MINUTES} minutes, at any point in its exchange`,
      shape: "diamond",
    },
    { id: "log", label: "Log", short: "Log", title: "Every station in the log", shape: "square" },
    {
      id: "pskreporter",
      label: "PSK Reporter",
      short: "PSK",
      title: "Stations that have reported hearing your signal to PSK Reporter",
      shape: "triangle",
    },
  ];
  /** The Grid layer's levels, shown under it in the Show menu. */
  const GRID_LEVELS: { id: keyof GridLines; label: string; title: string }[] = [
    { id: "fields", label: "Fields (RE)", title: "Two-character fields, 20° × 10°" },
    { id: "squares", label: "Squares (RE78)", title: "Four-character squares, 2° × 1°, once zoomed in far enough to see them" },
    {
      id: "subsquares",
      label: "Subsquares (RE78ir)",
      title: "Six-character subsquares, 5′ × 2.5′, once zoomed well in",
    },
    { id: "labels", label: "Names", title: "Each square named, at the finest level ticked that there is room for" },
  ];

  /** Names and lines that can be written on the map. */
  const LABELS: { id: keyof MapLabels; label: string; title: string }[] = [
    { id: "countries", label: "Countries", title: "Country names, as zooming in makes room" },
    { id: "entities", label: "DXCC entities", title: "DXCC entity names, as zooming in makes room" },
    {
      id: "prefixes",
      label: "Prefixes",
      title: "Each DXCC entity's main prefix (with Entities on, written above the name)",
    },
    {
      id: "parallels",
      label: "Equator, tropics, polar circles",
      title: "The equator, the tropics of Cancer and Capricorn, and the Arctic and Antarctic circles, for today's tilt of the Earth's axis",
    },
    { id: "cqZones", label: "CQ zones", title: "CQ zone boundaries (dashed) and numbers" },
    { id: "ituZones", label: "ITU zones", title: "ITU zone boundaries (dotted) and numbers" },
    {
      id: "iaruRegions",
      label: "IARU regions",
      title: "The three IARU (ITU) regions, which set the band plans: the ITU's dividing lines at sea and country borders on land",
    },
    { id: "continents", label: "Continents", title: "NA, SA, EU, AF, AS, OC and AN, as cluster spots and WAC count them" },
    {
      id: "states",
      label: "States and provinces",
      title: "US states, Canadian provinces and territories, Australian states and Japanese prefectures: borders and codes",
    },
    {
      id: "magneticEquator",
      label: "Magnetic equator",
      title: "The magnetic dip equator, from IGRF-14 for today: trans-equatorial propagation runs between stations either side of it",
    },
    { id: "dateLine", label: "Date line", title: "The International Date Line, as it actually runs" },
    {
      id: "antipode",
      label: "Antipode",
      title: "The point on the far side of the world from your station (on the azimuthal map, the whole rim is)",
    },
    {
      id: "coordinates",
      label: "Latitude and longitude",
      title: "Latitude and longitude figures round the edge of the flat map, with lines to match",
    },
  ];

  /** The server keeps PSK Reporter reports this long; the map shows up to this. */
  const PSK_KEEP_MINUTES = 120;

  const LAYERS: { id: keyof MapLayers; label: string; title: string }[] = [
    { id: "greyline", label: "Greyline", title: "Night, twilight and the day/night terminator" },
    { id: "grid", label: "Grid squares", title: "Maidenhead grid lines: choose fields, squares and subsquares, and their names, below" },
    {
      id: "rings",
      label: "Distance rings",
      title: "2,500, 5,000, 10,000 and 15,000 km from your station (the azimuthal map always has its own)",
    },
    { id: "paths", label: "Paths", title: "Great-circle paths from your station to spots and stations heard" },
    {
      id: "aurora",
      label: "Aurora",
      title: "NOAA's aurora forecast: where aurora may be seen overhead in the next half hour or so",
    },
    {
      id: "muf",
      label: "MUF map",
      title: "The highest frequency reaching 3000 km in one hop: a line at the bottom of each band, from the built-in model corrected by ionosondes",
    },
    {
      id: "drap",
      label: "Absorption",
      title: "NOAA's D-region absorption map: where solar flares and proton events are absorbing the lower bands",
    },
    {
      id: "ionosondes",
      label: "Ionosondes",
      title: "Ionosondes and their latest foF2, the highest frequency the F2 layer returns straight up",
    },
    {
      id: "reports",
      label: "Reports vs forecast",
      title: "With Propagation set to Forecast, Now: the last 30 minutes' reports between stations near you and far away, set against the forecast",
    },
  ];

  const home = $derived.by<LatLon | null>(() => {
    const grid = app.station?.grid_square;
    return grid ? locatorToLatLon(grid) : null;
  });

  /** The longitude the map opens on: the station's, or the one saved as the default. */
  const defaultLon = $derived(mapPrefs.centre.kind === "longitude" ? mapPrefs.centre.lon : (home?.lon ?? 0));

  let view = $state<MercatorView>(viewCentredOn({ lat: 0, lon: 0 }));
  /** The azimuthal map's zoom: 1 is the whole world. Starts there each time. */
  let azZoom = $state(1);
  /** The azimuthal map needs the station's position to centre on. */
  const azimuthal = $derived(mapPrefs.projection === "azimuthal" && home !== null);
  /** Where the beam points, once rotator control can say. Nothing reports it yet. */
  const beam: number | null = null;
  let hover = $state<LatLon | null>(null);
  let hoverPoint = $state<MapPoint | null>(null);
  /** The live report under the pointer, with the forecast shown. */
  let hoverCheck = $state<ReportCheck | null>(null);
  const REPORT_SOURCE: Record<ReportCheck["source"], string> = {
    cluster: "DX cluster",
    wsjtx: "your WSJT-X",
    pskreporter: "PSK Reporter",
  };
  const reportAge = (s: number) => (s < 90 ? "just now" : `${Math.round(s / 60)} min ago`);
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
    if (azimuthal) azZoom = 1;
    else view = viewCentredOn({ lat: 0, lon: defaultLon });
  }

  // Centre on the default when the map opens, and again if the default itself changes (the
  // station's grid square arrives from the server, or a new default is chosen). Dragging
  // doesn't change the default, so it doesn't snap back.
  $effect(() => {
    void defaultLon;
    untrack(recentre);
  });

  const atDefault = $derived(
    azimuthal ? azZoom < 1.01 : Math.abs(view.centreLon - defaultLon) < 0.5 && view.zoom < 1.01,
  );

  function makeDefault() {
    mapPrefs.setCentre({ kind: "longitude", lon: Math.round(view.centreLon * 10) / 10 });
  }

  // ------------------------------------------------------------------------------------------
  // The filter: which band and mode what is plotted must be on, chosen here or taken from the
  // radio. Shading and propagation can follow it.

  /** Modes to filter and shade by: the DXCC mode groups first, then the common modes. */
  const MODES: { value: string; label: string }[] = [
    { value: "", label: "All modes" },
    { value: "cw", label: "CW" },
    { value: "phone", label: "Phone" },
    { value: "digital", label: "Digital" },
    ...["FT8", "FT4", "RTTY", "PSK31", "JT65"].map((m) => ({ value: m, label: m })),
  ];
  /** The modes offered by name, which the radio's mode can be matched to (FT8 from WSJT-X). */
  const NAMED_MODES = MODES.map((m) => m.value).filter((v) => v !== "" && v === v.toUpperCase());
  const modeLabel = (mode: string) => MODES.find((m) => m.value === mode)?.label ?? mode;

  /** The band and mode the radio is on (or WSJT-X, with no radio link), when either says. */
  const radio = $derived(radioBandMode(app.rig, app.wsjtx, NAMED_MODES));
  const followRadio = $derived(mapPrefs.filter.followRadio);
  /** The filter in force: the radio's band and mode while following it and it says, else
   *  those chosen here. */
  const filter = $derived.by<BandMode>(() => {
    const { band, mode } = mapPrefs.filter;
    if (!followRadio || !radio) return { band, mode };
    return { band: radio.band ?? band, mode: radio.mode ?? mode };
  });
  const filterBands = $derived(bandChoices(app.bands, COMMON_BANDS, filter.band));
  const filterModes = $derived(
    MODES.some((m) => m.value === filter.mode) ? MODES : [...MODES, { value: filter.mode, label: filter.mode }],
  );
  /** "20m CW", "20m", "CW" or "all bands and modes", for the cards that follow the filter. */
  const filterText = $derived(
    [filter.band, filter.mode ? modeLabel(filter.mode) : ""].filter(Boolean).join(" ") || "all bands and modes",
  );

  function setFollowRadio(on: boolean) {
    // Turning it off keeps what the radio was on, so the map doesn't change under you.
    mapPrefs.setFilter(on ? { followRadio: true } : { followRadio: false, band: filter.band, mode: filter.mode });
  }

  const followTitle = $derived.by(() => {
    if (!followRadio) return "Follow the radio: set the band and mode from the radio (or WSJT-X) as it changes";
    if (!radio) return "Following the radio, but neither the radio nor WSJT-X is connected: the band and mode chosen last are used meanwhile. Click to stop following.";
    return `Following the ${radio.from === "radio" ? "radio" : "WSJT-X dial"}: ${radio.band ?? "band not known"}, ${radio.mode ? modeLabel(radio.mode) : "mode not known"}. Click to choose the band and mode yourself.`;
  });

  /** WSJT-X's band and mode: every station it heard is on them. */
  const wsjtxOn = $derived.by(() => {
    const s = app.wsjtx?.connected ? app.wsjtx.status : null;
    return { band: s && s.dial_freq_hz > 0 ? bandForFreq(s.dial_freq_hz / 1e6) : null, mode: s?.mode || null };
  });

  // ------------------------------------------------------------------------------------------
  // What is plotted

  /** Spots on the filter's band and mode. */
  const shownSpots = $derived(spots.filter((s) => passesFilter(filter, bandForFreq(s.freq_khz / 1000), s.mode)));
  const clusterPoints = $derived(shownSpots.map(spotPoint).filter((p): p is MapPoint => p !== null));
  /** Whether a decode is from since WSJT-X last changed band, with the clearing on. A decode
   *  period under way at the change was recorded on the old band, so it is left out too. */
  function sinceBandChange(decode: WsjtxDecode): boolean {
    const since = mapPrefs.wsjtx.clearOnBandChange ? heardBand.changedAt : 0;
    if (since === 0) return true;
    const at = decodeTimeMs(decode.time);
    return at === null || at >= since;
  }

  // WSJT-X changed band: forget the stations heard on the old one, if asked to.
  let clearedAt = heardBand.changedAt;
  $effect(() => {
    const changedAt = heardBand.changedAt;
    untrack(() => {
      if (changedAt === clearedAt) return;
      clearedAt = changedAt;
      if (mapPrefs.wsjtx.clearOnBandChange) heard = new Map();
    });
  });

  /** The station's own callsign without any /P or prefix, to leave it off the heard list:
   *  WSJT-X decodes the other station's replies, which name us too. */
  const ownCall = $derived(baseCall(app.station?.callsign ?? ""));
  function baseCall(call: string): string {
    const parts = call.toUpperCase().split("/");
    return parts.reduce((a, b) => (b.length > a.length ? b : a), "");
  }
  /** Stations heard, other than us, while WSJT-X is on the filter's band and mode. */
  const shownHeard = $derived(
    passesFilter(filter, wsjtxOn.band, wsjtxOn.mode)
      ? [...heard.values()].filter((e) => baseCall(e.heard.call) !== ownCall)
      : [],
  );
  const heardPoints = $derived(shownHeard.map(heardPoint).filter((p): p is MapPoint => p !== null));
  const logPoints = $derived(logged.map(loggedPoint).filter((p): p is MapPoint => p !== null));

  /** Reports within the chosen time, as seconds since 1970 (moves with the minute tick). */
  const pskFilter = $derived({
    band: filter.band,
    since: Math.floor(now.getTime() / 1000) - mapPrefs.psk.minutes * 60,
  });
  /** Reports in the filter's mode (the band is left to `pskPoints`). */
  const shownReports = $derived(filter.mode ? reports.filter((r) => modeMatches(filter.mode, r.mode)) : reports);
  const reportPoints = $derived(pskPoints(shownReports, pskFilter));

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
    (mapPrefs.sources.cluster ? shownSpots.length - clusterPoints.length : 0) +
      (mapPrefs.sources.wsjtx ? shownHeard.length - heardPoints.length : 0) +
      (mapPrefs.sources.log ? logged.length - logPoints.length : 0) +
      (mapPrefs.sources.pskreporter ? pskReceiverCount(shownReports, pskFilter) - reportPoints.length : 0),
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
      for (const d of decodes) if (sinceBandChange(d)) rememberHeard(stations, d);
      heard = stations;
    } catch (e) {
      failed(e);
    }
  }

  async function loadLog() {
    const api = app.api;
    try {
      const list = await api.listLoggedStations({
        limit: MAX_LOGGED,
        bands: filter.band ? [filter.band] : [],
        modes: logModes(filter.mode),
      });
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
    void [app.logVersion, filter.band, filter.mode];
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
      for (const decode of list) if (sinceBandChange(decode)) changed = rememberHeard(next, decode) || changed;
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
      onAurora: (forecast) => {
        if (mapPrefs.layers.aurora) aurora = forecast;
      },
      onDrap: (map) => {
        if (mapPrefs.layers.drap) drap = map;
      },
      onIonosondes: (set) => {
        if (mapPrefs.layers.ionosondes) ionosondes = set;
      },
      onMuf: (map) => {
        if (mapPrefs.layers.muf && mufHours === 0) muf = map;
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
  /** Modes to shade by: the same as the filter's. */
  const SHADE_MODES = MODES;
  /** The band and mode the shading counts: its own, or the filter's. */
  const shadeView = $derived(
    mapPrefs.shade.follow ? { ...mapPrefs.shade, band: filter.band, mode: filter.mode } : mapPrefs.shade,
  );

  let awardMap = $state.raw<AwardMap | null>(null);
  let hoverArea = $state<string | null>(null);

  $effect(() => {
    void app.logVersion;
    const { kind, band, mode } = shadeView;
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
  /** Boundaries drawn as labels that the key explains (zones not shaded, which have their
   *  own key, and IARU regions). */
  const zoneKey = $derived(
    (mapPrefs.labels.cqZones && mapPrefs.shade.kind !== "cq") ||
      (mapPrefs.labels.ituZones && mapPrefs.shade.kind !== "itu") ||
      mapPrefs.labels.iaruRegions,
  );
  /** "DXCC entities on 20m CW", for the key. */
  const shadeTitle = $derived.by(() => {
    const { band, mode } = shadeView;
    const on = [band, mode ? modeLabel(mode) : ""].filter(Boolean).join(" ");
    return `${shadeInfo?.label ?? ""}${on ? ` on ${on}` : ""}`;
  });

  // ------------------------------------------------------------------------------------------
  // Propagation: who is hearing whom now, or where the log worked at this hour and season

  const PROP_MODES: { id: PropMode; label: string }[] = [
    { id: "off", label: "Off" },
    { id: "live", label: "Live reports" },
    { id: "log", label: "From my log" },
    { id: "forecast", label: "Forecast" },
  ];
  const SIGNAL_LABEL: Record<ForecastSignal, string> = { ssb: "SSB", cw: "CW", ft8: "FT8" };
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

  // Only the bands the station works on (every band when none are chosen in Settings).
  const shadeBands = $derived(bandChoices(app.bands, COMMON_BANDS, mapPrefs.shade.band));
  const propBands = $derived(stationBands(app.bands, PROP_BANDS));

  // Following the filter: its band (when propagation covers that band) and, for the forecast,
  // its mode as the kind of signal. Otherwise propagation's own choices.
  const propFollow = $derived(mapPrefs.prop.follow);
  /** The bands chosen: the filter's band, or every band when the filter has none. */
  const propChosen = $derived(
    propFollow ? (filter.band && propBands.includes(filter.band) ? [filter.band] : []) : mapPrefs.prop.bands,
  );
  /** The filter's band, while it can be forecast. */
  const followForecastBand = $derived(
    propFollow && filter.band !== "" && (FORECAST_BANDS as readonly string[]).includes(filter.band),
  );
  const propForecastBand = $derived(followForecastBand ? filter.band : mapPrefs.prop.forecastBand);
  const followSignal = $derived(propFollow && signalForMode(filter.mode) !== null);
  const propSignal = $derived<ForecastSignal>(followSignal ? signalForMode(filter.mode)! : mapPrefs.prop.signal);
  const forecastBands = $derived(stationBands(app.bands, FORECAST_BANDS, propForecastBand));
  /** The bands to ask the server for: those picked, else the station's; none means every band. */
  const propQuery = $derived(
    propChosen.length > 0 ? propChosen : propBands.length === PROP_BANDS.length ? [] : propBands,
  );

  function toggleBand(band: string) {
    const bands = mapPrefs.prop.bands.includes(band)
      ? mapPrefs.prop.bands.filter((b) => b !== band)
      : [...mapPrefs.prop.bands, band];
    mapPrefs.setProp({ bands: propBands.filter((b) => bands.includes(b)) });
    if (propSettings?.global) void putFeed(true);
  }
  function toggleSource(source: PathSource) {
    const sources = mapPrefs.prop.sources.includes(source)
      ? mapPrefs.prop.sources.filter((s) => s !== source)
      : [...mapPrefs.prop.sources, source];
    mapPrefs.setProp({ sources: sources.length === PROP_SOURCES.length ? [] : sources });
  }
  /** A band is shown when it is chosen, or when none are (which means all). */
  const bandShown = (band: string) =>
    mapPrefs.prop.bands.length === 0 ? propBands.includes(band) : mapPrefs.prop.bands.includes(band);

  const rate = (n: number) => (n >= 1000 ? `${(n / 1000).toFixed(1)}k/min` : `${n}/min`);

  /** A source is shown when it is chosen, or when none are (which means all). */
  const sourceOn = (source: PathSource) => mapPrefs.prop.sources.length === 0 || mapPrefs.prop.sources.includes(source);

  /** The worldwide feed follows the bands chosen here, or every band when none are. */
  async function putFeed(global: boolean) {
    feedSwitching = true;
    try {
      const bands = propQuery.length ? [...propQuery] : [...PROP_BANDS];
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
      const { minutes, sources } = mapPrefs.prop;
      const bands = [...propQuery];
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
      const list = await api.getPropSeason([...propQuery]);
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
    const { mode, minutes, sources } = mapPrefs.prop;
    void [propQuery, minutes, sources];
    if (!app.connected || mode !== "live") return;
    untrack(() => void loadPaths());
    const timer = setInterval(() => void loadPaths(), PROP_POLL_MS);
    return () => clearInterval(timer);
  });
  $effect(() => {
    void [app.logVersion, propQuery];
    if (!app.connected || mapPrefs.prop.mode !== "log") return;
    untrack(() => void loadSeason());
    const timer = setInterval(() => void loadSeason(), SEASON_POLL_MS);
    return () => clearInterval(timer);
  });

  /** Live paths, in the filter's mode when propagation follows it. */
  const shownPaths = $derived(
    propFollow && filter.mode ? propPaths.filter((p) => modeMatches(filter.mode, p.mode)) : propPaths,
  );

  // Following the filter with the worldwide feed on: the feed's bands follow the filter's.
  let feedKey: string | null = null;
  $effect(() => {
    const key = propQuery.join(",");
    untrack(() => {
      const before = feedKey;
      feedKey = key;
      if (before !== null && before !== key && propFollow && propSettings?.global) void putFeed(true);
    });
  });

  const heat = $derived.by(() => {
    if (mapPrefs.prop.mode === "live") return pathHeat(shownPaths, mapPrefs.prop.minutes, MAX_LINKS);
    if (mapPrefs.prop.mode === "log") return seasonHeat(seasonPoints, home);
    return null;
  });

  /** Paths (or worked squares) per band, for the key, long to short. */
  const propCounts = $derived.by(() => {
    const counts = new Map<string, number>();
    if (mapPrefs.prop.mode === "live") for (const p of shownPaths) counts.set(p.band, (counts.get(p.band) ?? 0) + 1);
    if (mapPrefs.prop.mode === "log") for (const p of seasonPoints) counts.set(p.band, (counts.get(p.band) ?? 0) + p.qsos);
    return propBands.filter((b) => counts.has(b)).map((band) => ({ band, count: counts.get(band) ?? 0 }));
  });
  const linkCount = $derived(heat?.links.length ?? 0);
  const qsoLinks = $derived(heat?.links.some((l) => l.qso) ?? false);
  const hoverBands = $derived(heatAt(hoverHeat));

  const windowLabel = (m: number) => (m < 60 ? `${m} min` : `${m / 60} h`);
  const signed = (db: number) => `${db > 0 ? "+" : ""}${db} dB`;

  // ------------------------------------------------------------------------------------------
  // Aurora: NOAA's forecast, kept current by the server

  let aurora = $state.raw<AuroraMap | null>(null);

  $effect(() => {
    if (!app.connected || !mapPrefs.layers.aurora) return;
    const api = app.api;
    untrack(() => {
      api
        .getAurora()
        .then((a) => {
          if (api === app.api) aurora = a;
        })
        .catch(failed);
    });
  });

  /** "20:31 UTC", the time the forecast is for. */
  const auroraTime = $derived.by(() => {
    const t = aurora?.forecast ? new Date(aurora.forecast) : null;
    return t && !Number.isNaN(t.getTime()) ? `${t.toISOString().slice(11, 16)} UTC` : null;
  });
  const auroraHere = $derived(
    mapPrefs.layers.aurora && aurora && hover ? auroraAt(aurora, hover.lat, hover.lon) : 0,
  );

  // ------------------------------------------------------------------------------------------
  // Forecasts and readings: the MUF map, absorption, ionosondes, and the forecast for one
  // band set against live reports

  let drap = $state.raw<DrapMap | null>(null);
  let ionosondes = $state.raw<IonosondeSet | null>(null);
  /** Only stations with a current reading are shown: the list keeps silent ones too. */
  const liveIonosondes = $derived(ionosondes ? currentIonosondes(ionosondes.stations, now.getTime()) : []);
  let muf = $state.raw<MufMap | null>(null);
  let coverage = $state.raw<CoverageMap | null>(null);
  /** Reports on the forecast band, for setting the forecast against. */
  let checkPaths = $state.raw<PropPath[]>([]);
  const forecastOn = $derived(mapPrefs.prop.mode === "forecast");
  /** The MUF map follows the forecast's hours ahead when the forecast is shown. */
  const mufHours = $derived(forecastOn ? mapPrefs.prop.hours : 0);

  /** Fetches something while a layer is on, and again every so often. */
  function keepFetching(on: () => boolean, fetch: () => Promise<void>, everyMs: number) {
    $effect(() => {
      if (!app.connected || !on()) return;
      untrack(() => void fetch().catch(failed));
      const timer = setInterval(() => void fetch().catch(failed), everyMs);
      return () => clearInterval(timer);
    });
  }
  keepFetching(() => mapPrefs.layers.drap, async () => {
    const api = app.api;
    const map = await api.getDrap();
    if (api === app.api) drap = map;
  }, 5 * 60_000);
  keepFetching(() => mapPrefs.layers.ionosondes, async () => {
    const api = app.api;
    const set = await api.getIonosondes();
    if (api === app.api) ionosondes = set;
  }, 10 * 60_000);
  keepFetching(() => mapPrefs.layers.muf && (void mufHours, true), async () => {
    const api = app.api;
    const map = await api.getMufForecast(mufHours);
    if (api === app.api) muf = map;
  }, 10 * 60_000);
  keepFetching(
    () => forecastOn && home !== null && (void [propForecastBand, propSignal, mapPrefs.prop.hours], true),
    async () => {
      const api = app.api;
      const map = await api.getCoverage(propForecastBand, propSignal, mapPrefs.prop.hours);
      if (api === app.api) coverage = map;
    },
    10 * 60_000,
  );
  // Live reports only count against the forecast for now.
  keepFetching(
    () => forecastOn && mapPrefs.layers.reports && mapPrefs.prop.hours === 0 && (void propForecastBand, true),
    async () => {
      const api = app.api;
      const list = await api.getPropPaths({ bands: [propForecastBand], minutes: 30 });
      if (api === app.api) checkPaths = list;
    },
    60_000,
  );
  $effect(() => {
    if (!forecastOn) {
      coverage = null;
      checkPaths = [];
    }
  });

  const comparison = $derived(
    forecastOn && mapPrefs.layers.reports && coverage && home && mapPrefs.prop.hours === 0
      ? compareWithReports(coverage.grid, checkPaths, home, coverage.band)
      : null,
  );

  const mufHere = $derived(mapPrefs.layers.muf && muf && hover ? gridAt(muf.grid, hover.lat, hover.lon) : null);
  const drapHere = $derived(
    mapPrefs.layers.drap && drap?.grid && hover ? gridAt(drap.grid, hover.lat, hover.lon) : null,
  );
  const coverageHere = $derived(forecastOn && coverage && hover ? gridAt(coverage.grid, hover.lat, hover.lon) : null);
  /** The nearest ionosonde to the pointer, within 400 km. */
  const ionosondeHere = $derived.by<Ionosonde | null>(() => {
    if (!mapPrefs.layers.ionosondes || !ionosondes || !hover) return null;
    let best: Ionosonde | null = null;
    let bestKm = 400;
    for (const s of liveIonosondes) {
      const d = pathBetween(hover, s).shortKm;
      if (d < bestKm) [best, bestKm] = [s, d];
    }
    return best;
  });
  const ago = (iso: string) => {
    const t = Date.parse(iso.endsWith("Z") ? iso : `${iso}Z`);
    if (Number.isNaN(t)) return "";
    const m = Math.max(0, Math.round((now.getTime() - t) / 60_000));
    return m < 60 ? `${m} min ago` : `${Math.round(m / 60)} h ago`;
  };
  const hoursLabel = (h: number) => (h === 0 ? "Now" : `+${h} h`);
  const utc = (iso: string) => `${iso.slice(11, 16)} UTC`;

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

  // ------------------------------------------------------------------------------------------
  // The control cards: one line each while folded, saying what they are set to

  /** "Greyline, Paths", or "4 on", or "None". */
  function onList(items: { id: string; label: string }[], on: (id: string) => boolean): string {
    const names = items.filter((i) => on(i.id)).map((i) => i.label);
    return names.length === 0 ? "None" : names.length <= 2 ? names.join(", ") : `${names.length} on`;
  }
  /** "(filter)" after a summary when the card follows the filter. */
  const FOLLOWS = "↳ filter";

  const shadeSummary = $derived.by(() => {
    if (mapPrefs.shade.kind === "none") return "Off";
    const what = SHADES.find((s) => s.id === mapPrefs.shade.kind)?.label ?? "";
    const { band, mode } = shadeView;
    const on = [band, mode ? modeLabel(mode) : ""].filter(Boolean).join(" ") || "all";
    return `${what} · ${on}${mapPrefs.shade.follow ? ` ${FOLLOWS}` : ""}`;
  });
  const propSummary = $derived.by(() => {
    const p = mapPrefs.prop;
    const follows = propFollow ? ` ${FOLLOWS}` : "";
    const bands = propChosen.length === 0 ? "all bands" : propChosen.length <= 2 ? propChosen.join(" ") : `${propChosen.length} bands`;
    switch (p.mode) {
      case "off":
        return "Off";
      case "live":
        return `Live · ${windowLabel(p.minutes)} · ${bands}${follows}`;
      case "log":
        return `From my log · ${bands}${follows}`;
      case "forecast":
        return `Forecast · ${propForecastBand} ${SIGNAL_LABEL[propSignal]} · ${hoursLabel(p.hours)}${follows}`;
    }
  });
  const layersSummary = $derived(onList(LAYERS, (id) => mapPrefs.layers[id as keyof MapLayers]));
  const labelsSummary = $derived(onList(LABELS, (id) => mapPrefs.labels[id as keyof MapLabels]));
  const anyLabels = $derived(LABELS.some((l) => mapPrefs.labels[l.id]));
  const anyLayers = $derived(LAYERS.some((l) => mapPrefs.layers[l.id]));

  // A narrow screen (half a laptop, the companion strip): the filter stays, the cards fold
  // into one button above the map, and the controls never go down the side.
  let panelWidth = $state(1200);
  let foldOpen = $state(false);
  const foldControls = $derived(panelWidth < 760);
  /** Cards open in place down the side and in the narrow-screen fold; over the map on top. */
  const sideControls = $derived(mapPrefs.controls === "side" && !foldControls);
</script>

<section
  class="panel map-panel"
  class:side-controls={sideControls}
  class:folded-controls={foldControls}
  bind:clientWidth={panelWidth}
>
  <div class="panel-head map-toolbar">
    <h2>World map</h2>

    <!-- The filter: always shown. What is plotted, and the band and mode it must be on. -->
    <div class="map-filter" role="group" aria-label="What is plotted, and on which band and mode">
      <span class="map-filter-title" aria-hidden="true">Plot</span>
      <div class="plot-chips" role="group" aria-label="Plot">
        {#each SOURCES as source (source.id)}
          {@const on = mapPrefs.sources[source.id]}
          <button
            type="button"
            class="plot-chip"
            aria-pressed={on}
            title="{source.label}: {source.title}. Click to {on ? 'hide' : 'plot'} them."
            onclick={() => mapPrefs.toggleSource(source.id)}
          >
            <span class="shape {source.shape}" aria-hidden="true"></span>{source.short}{#if on}<span class="count">{counts[source.id]}</span>{/if}
          </button>
        {/each}
      </div>
      <div class="filter-row">
        <label>
          <span class="visually-hidden">Band</span>
          <select
            value={filter.band}
            disabled={followRadio}
            onchange={(e) => mapPrefs.setFilter({ band: e.currentTarget.value })}
            title={followRadio ? "The radio's band: turn off Follow radio to choose" : "Plot only what is on one band"}
          >
            <option value="">All bands</option>
            {#each filterBands as b (b)}<option value={b}>{b}</option>{/each}
          </select>
        </label>
        <label>
          <span class="visually-hidden">Mode</span>
          <select
            value={filter.mode}
            disabled={followRadio}
            onchange={(e) => mapPrefs.setFilter({ mode: e.currentTarget.value })}
            title={followRadio ? "The radio's mode: turn off Follow radio to choose" : "Plot only what is in one mode or mode group"}
          >
            {#each filterModes as m (m.value)}<option value={m.value}>{m.label}</option>{/each}
          </select>
        </label>
        <button
          type="button"
          class="follow-radio"
          class:waiting={followRadio && !radio}
          aria-pressed={followRadio}
          title={followTitle}
          onclick={() => setFollowRadio(!followRadio)}
        >
          <svg viewBox="0 0 16 16" aria-hidden="true"
            ><rect x="1.5" y="5.5" width="13" height="8.5" rx="1.5" /><path d="M4 5.5 12 2" /><circle cx="5.5" cy="9.75" r="2" /><path d="M10 8.5h2.5M10 11h2.5" /></svg
          >
          Follow radio
        </button>
        {#if mapPrefs.sources.wsjtx}
          <label
            class="check filter-check"
            title="When WSJT-X changes band, clear the stations it heard on the old band, rather than leaving them on the map for up to {HEARD_MINUTES} minutes"
          >
            <input
              type="checkbox"
              checked={mapPrefs.wsjtx.clearOnBandChange}
              onchange={() => mapPrefs.setWsjtx({ clearOnBandChange: !mapPrefs.wsjtx.clearOnBandChange })}
            />
            Clear WSJT-X on band change
          </label>
        {/if}
        {#if mapPrefs.sources.pskreporter}
          <label class="psk-window">
            <span class="visually-hidden">PSK Reporter time window</span>
            <select
              class="compact"
              value={mapPrefs.psk.minutes}
              onchange={(e) => mapPrefs.setPsk({ minutes: Number(e.currentTarget.value) })}
              title="How far back to show PSK Reporter's reports of your signal"
            >
              {#each PSK_MINUTES as m (m)}
                <option value={m}>PSK: {m < 60 ? `${m} min` : `${m / 60} h`}</option>
              {/each}
            </select>
          </label>
        {/if}
      </div>
    </div>

    {#snippet cards(stacked: boolean)}
      <MapCard id="shade" title="Shade" summary={shadeSummary} active={mapPrefs.shade.kind !== "none"} {stacked}>
        <label class="card-field">
          <span>Shade</span>
          <select
            value={mapPrefs.shade.kind}
            onchange={(e) => mapPrefs.setShade({ kind: e.currentTarget.value as ShadeKind })}
            title="Shade what the log has worked (hatched) and confirmed (solid)"
          >
            {#each SHADES as s (s.id)}<option value={s.id}>{s.label}</option>{/each}
          </select>
        </label>
        {#if mapPrefs.shade.kind !== "none"}
          <label class="check" title="Count QSOs on the filter's band and mode (and the radio's, while following it)">
            <input
              type="checkbox"
              checked={mapPrefs.shade.follow}
              onchange={() => mapPrefs.setShade({ follow: !mapPrefs.shade.follow })}
            />
            Follow the filter
          </label>
          {#if mapPrefs.shade.follow}
            <span class="card-note">Counting QSOs on {filterText}</span>
          {:else}
            <div class="card-pair">
              <label>
                <span class="visually-hidden">Shade by band</span>
                <select
                  value={mapPrefs.shade.band}
                  onchange={(e) => mapPrefs.setShade({ band: e.currentTarget.value })}
                  title="Count QSOs on one band, or all"
                >
                  <option value="">All bands</option>
                  {#each shadeBands as b (b)}<option value={b}>{b}</option>{/each}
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
            </div>
          {/if}
        {/if}
      </MapCard>

      <MapCard id="prop" title="Propagation" summary={propSummary} active={propOn} {stacked}>
        <label class="card-field">
          <span>Show</span>
          <select
            value={mapPrefs.prop.mode}
            onchange={(e) => mapPrefs.setProp({ mode: e.currentTarget.value as PropMode })}
            title="Glow where stations are hearing each other now, by band; where your log worked at this hour and time of year; or the forecast for one band"
          >
            {#each PROP_MODES as m (m.id)}<option value={m.id}>{m.label}</option>{/each}
          </select>
        </label>
        {#if propOn}
          <label
            class="check"
            title={forecastOn
              ? "Forecast the filter's band, for its kind of signal (CW, SSB, or FT8 for data)"
              : "Show only the filter's band, and with live reports only its mode"}
          >
            <input type="checkbox" checked={propFollow} onchange={() => mapPrefs.setProp({ follow: !propFollow })} />
            Follow the filter
          </label>
        {/if}
        {#if forecastOn}
          {#if propFollow && followForecastBand && followSignal}
            <span class="card-note">Forecasting {propForecastBand} {SIGNAL_LABEL[propSignal]}, from the filter</span>
          {:else}
            {#if propFollow}
              <span class="card-note">
                {followForecastBand ? `${propForecastBand} from the filter;` : "The filter has no band to forecast:"}
                {followSignal ? `${SIGNAL_LABEL[propSignal]} from the filter` : "choose below"}
              </span>
            {/if}
            <div class="card-pair">
              {#if !followForecastBand}
                <label>
                  <span class="visually-hidden">Forecast band</span>
                  <select
                    value={mapPrefs.prop.forecastBand}
                    onchange={(e) => mapPrefs.setProp({ forecastBand: e.currentTarget.value })}
                    title="The band to forecast"
                  >
                    {#each forecastBands as b (b)}<option value={b}>{b}</option>{/each}
                  </select>
                </label>
              {/if}
              {#if !followSignal}
                <label>
                  <span class="visually-hidden">Kind of signal</span>
                  <select
                    value={mapPrefs.prop.signal}
                    onchange={(e) => mapPrefs.setProp({ signal: e.currentTarget.value as ForecastSignal })}
                    title="The kind of signal: FT8 gets through when SSB can't"
                  >
                    {#each FORECAST_SIGNALS as m (m)}<option value={m}>{SIGNAL_LABEL[m]}</option>{/each}
                  </select>
                </label>
              {/if}
            </div>
          {/if}
          <label class="card-field">
            <span>When</span>
            <select
              value={mapPrefs.prop.hours}
              onchange={(e) => mapPrefs.setProp({ hours: Number(e.currentTarget.value) })}
              title="Now, or hours ahead. Live reports are set against the forecast for now."
            >
              {#each FORECAST_HOURS as h (h)}<option value={h}>{hoursLabel(h)}</option>{/each}
            </select>
          </label>
        {:else if propOn}
          {#if propFollow}
            <span class="card-note">
              {propChosen.length > 0
                ? `${propChosen[0]}${mapPrefs.prop.mode === "live" && filter.mode ? ` ${modeLabel(filter.mode)}` : ""}, from the filter`
                : filter.band
                  ? `The filter's band (${filter.band}) has no propagation data: every band is shown`
                  : "Every band, as the filter has none"}
            </span>
          {:else}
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
              {#each propBands as band (band)}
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
        {/if}
        {#if mapPrefs.prop.mode === "live"}
          <label class="card-field">
            <span>Reports from the last</span>
            <select
              value={mapPrefs.prop.minutes}
              onchange={(e) => mapPrefs.setProp({ minutes: Number(e.currentTarget.value) })}
              title="How far back reports count. Older reports fade."
            >
              {#each PROP_MINUTES as m (m)}<option value={m}>{windowLabel(m)}</option>{/each}
            </select>
          </label>
          <span class="card-head">Reports from</span>
          {#each PROP_SOURCES as source (source.id)}
            <label class="check" title={source.title}>
              <input type="checkbox" checked={sourceOn(source.id)} onchange={() => toggleSource(source.id)} />
              {source.label}
            </label>
          {/each}
          <label
            class="check"
            title="Follow everything PSK Reporter hears worldwide on the bands shown (every band if All). Uses more network and memory on the server."
          >
            <input
              type="checkbox"
              checked={propSettings?.global ?? false}
              disabled={feedSwitching || !propSettings}
              onchange={() => void putFeed(!propSettings?.global)}
            />
            Worldwide feed
            {#if propSettings?.global}
              <span class="feed-tag" class:wait={feed?.state !== "connected"}
                >{feed?.state === "connected" ? rate(feed.per_minute) : (feed?.state ?? "…")}</span
              >
            {/if}
          </label>
        {/if}
      </MapCard>

      <MapCard id="layers" title="Layers" summary={layersSummary} active={anyLayers} {stacked} align="right">
        {#each LAYERS as layer (layer.id)}
          <label class="check" title={layer.title}>
            <input type="checkbox" checked={mapPrefs.layers[layer.id]} onchange={() => mapPrefs.toggle(layer.id)} />
            {layer.label}
          </label>
          {#if layer.id === "grid" && mapPrefs.layers.grid}
            <div class="card-indent" role="group" aria-label="Grid lines">
              {#each GRID_LEVELS as level (level.id)}
                <label class="check" title={level.title}>
                  <input type="checkbox" checked={mapPrefs.grid[level.id]} onchange={() => mapPrefs.toggleGrid(level.id)} />
                  {level.label}
                </label>
              {/each}
            </div>
          {/if}
        {/each}
      </MapCard>

      <MapCard id="labels" title="Labels" summary={labelsSummary} active={anyLabels} {stacked} align="right">
        {#each LABELS as item (item.id)}
          <label class="check" title={item.title}>
            <input type="checkbox" checked={mapPrefs.labels[item.id]} onchange={() => mapPrefs.toggleLabel(item.id)} />
            {item.label}
          </label>
        {/each}
      </MapCard>
    {/snippet}

    {#if foldControls}
      <!-- A narrow screen: the cards fold into one button, so the map gets the room. -->
      <details class="map-fold" bind:open={foldOpen}>
        <summary title="Shading, propagation, layers and labels">Controls <span aria-hidden="true">▾</span></summary>
        <div class="map-fold-body">{@render cards(true)}</div>
      </details>
    {:else}
      <div class="map-cards" role="group" aria-label="Map controls">{@render cards(sideControls)}</div>
    {/if}
    <div class="head-actions">
      <PopOutButton view="map" />
      <div class="segmented projection" role="group" aria-label="Projection">
        <button
          class="icon"
          aria-pressed={mapPrefs.projection === "mercator"}
          aria-label="Mercator map"
          onclick={() => mapPrefs.setProjection("mercator")}
          title="Mercator: the familiar flat map. Drag to move it, scroll to zoom."
        >
          <svg viewBox="0 0 16 16" aria-hidden="true"
            ><rect x="1.5" y="3" width="13" height="10" rx="1" /><path d="M1.5 8h13M6 3v10M10 3v10" /></svg
          >
        </button>
        <button
          class="icon"
          aria-pressed={mapPrefs.projection === "azimuthal"}
          aria-label="Azimuthal map, centred on your station"
          onclick={() => {
            mapPrefs.setProjection("azimuthal");
            azZoom = 1;
          }}
          disabled={!home}
          title={home
            ? "Azimuthal: centred on your station, with every place at its true distance and beam heading. Great circles from you are straight lines; the edge is the far side of the world."
            : "Azimuthal: needs your grid square in Settings, to centre the map on your station"}
        >
          <svg viewBox="0 0 16 16" aria-hidden="true"
            ><circle cx="8" cy="8" r="6.5" /><circle cx="8" cy="8" r="3.2" /><path d="M8 1.5v13M1.5 8h13" /></svg
          >
        </button>
      </div>
      <button
        class="icon"
        onclick={recentre}
        disabled={atDefault}
        title={azimuthal ? "Whole world: zoom back out (Home key)" : "Re-centre: back to the default centre (Home key)"}
        aria-label={azimuthal ? "Whole world" : "Re-centre"}
      >
        <svg viewBox="0 0 16 16" aria-hidden="true"
          ><circle cx="8" cy="8" r="4.5" /><path d="M8 1v3M8 12v3M1 8h3M12 8h3" /><circle cx="8" cy="8" r="1" class="fill" /></svg
        >
      </button>
      {#if !azimuthal}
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
      {/if}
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
      gridLines={mapPrefs.grid}
      labels={mapPrefs.labels}
      {home}
      homeLabel={app.station?.callsign ?? ""}
      {points}
      {now}
      onrecentre={recentre}
      clickable={(p) => p.source === "wsjtx"}
      onpointclick={(p) => void app.callInWsjtx(p.call)}
      onpointmenu={(p, e) => propCard.openMenu(e, { call: p.call, heard: mapPosition(p) })}
      onplacemenu={(p, e) => propCard.openMenu(e, { call: "", spot: { lat: p.lat, lon: p.lon } })}
      {working}
      {calling}
      {overlayVersion}
      shade={shading}
      bind:hoverArea
      {heat}
      bind:hoverHeat
      projection={azimuthal ? "azimuthal" : "mercator"}
      bind:azZoom
      {beam}
      aurora={mapPrefs.layers.aurora ? aurora : null}
      absorption={mapPrefs.layers.drap ? (drap?.grid ?? null) : null}
      coverage={forecastOn ? (coverage?.grid ?? null) : null}
      muf={mapPrefs.layers.muf ? (muf?.grid ?? null) : null}
      ionosondes={mapPrefs.layers.ionosondes ? liveIonosondes : []}
      checks={comparison?.checks ?? []}
      bind:hoverCheck
      oncheckmenu={(c, e) =>
        propCard.openMenu(e, { call: c.call, heard: { lat: c.lat, lon: c.lon, source: "grid" }, band: coverage?.band, mode: c.mode })}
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
      </div>
    {/if}

    <div class="map-readout" aria-live="off" data-map-overlay>
      {#if readout}
        {#if hoverCheck && !hoverPoint}
          {@const c = hoverCheck}
          <span class="mono point-call">{c.call}</span>
          <span
            >{c.farHeard ? "heard" : "was heard by"} <span class="mono">{c.near}</span>{#if c.snr !== null}&nbsp;<span class="mono">{signed(c.snr)}</span>{/if}{#if c.mode},
              {c.mode}{/if}, {reportAge(c.age)}, {REPORT_SOURCE[c.source]}</span
          >
          <span class="forecast-readout"
            ><span class="swatch check" class:agreed={c.agreed} class:missed={!c.agreed} aria-hidden="true"></span>Forecast {Math.round(c.predicted)}%: {c.agreed
              ? "agrees"
              : "had it closed"}</span
          >
          <span class="muted">Right-click for its propagation card</span>
        {:else if hoverPoint}
          <span class="mono point-call">{hoverPoint.call}</span>
          <span>{hoverPoint.detail}</span>
          {#if hoverPoint.approximate}<span class="muted">(placed by country)</span>{/if}
          {#if hoverPoint.source === "wsjtx"}<span class="muted">Click to call</span>{/if}
        {:else}
          <span class="mono locator">{readout.locator}</span>
          <span class="mono">{formatLatLon(readout.at)}</span>
          {#if hoverArea}<span class="shade-readout">{hoverArea}</span>{/if}
          {#if auroraHere > 0}
            <span class="aurora-readout" title="NOAA's forecast chance of seeing aurora overhead here"
              ><span class="swatch aurora" class:likely={auroraHere >= AURORA_LIKELY} aria-hidden="true"></span>Aurora {auroraHere}%</span
            >
          {/if}
          {#if coverageHere !== null && coverage}
            <span class="forecast-readout" title="The forecast chance of a usable {SIGNAL_LABEL[coverage.mode]} signal on {coverage.band} from your station to here"
              ><span class="swatch coverage" aria-hidden="true"></span>{coverage.band} {SIGNAL_LABEL[coverage.mode]}
              {Math.round(coverageHere)}%, {chanceWords(coverageHere)}</span
            >
          {/if}
          {#if mufHere !== null}
            <span title="The highest frequency reaching 3000 km in one hop from here (MUF 3000)"
              >MUF <span class="mono">{mufHere.toFixed(1)} MHz</span></span
            >
          {/if}
          {#if drapHere !== null && drapHere >= 1}
            <span class="absorption-readout" title="NOAA D-RAP: frequencies up to this lose at least 1 dB to absorption here"
              ><span class="swatch absorption" aria-hidden="true"></span>Absorbing up to <span class="mono">{drapHere.toFixed(1)} MHz</span></span
            >
          {/if}
          {#if ionosondeHere}
            <span title="The ionosonde's latest reading: foF2 is the highest frequency returned straight up"
              >{ionosondeHere.name}: foF2 <span class="mono">{ionosondeHere.fof2?.toFixed(1) ?? "–"}</span>{#if ionosondeHere.muf3000}, MUF
                <span class="mono">{ionosondeHere.muf3000.toFixed(1)}</span>{/if} MHz, {ago(ionosondeHere.time)}</span
            >
          {/if}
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
          Sun overhead at <span class="mono">{formatLatLon(sun, 1)}</span>.
          {#if azimuthal}
            Your station is in the middle: bearings are round the edge. Scroll to zoom, point at a station for
            details.
          {:else}
            Drag to move, scroll to zoom, point at a station for details.
          {/if}
        </span>
      {/if}
    </div>

    {#if points.length > 0 || unplaced > 0 || working || calling.length > 0 || shading || propOn || mapPrefs.layers.aurora || mapPrefs.layers.muf || mapPrefs.layers.drap || mapPrefs.layers.ionosondes || zoneKey || beam !== null}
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
        {#if forecastOn}
          <li class="shade-head">
            Forecast: {propForecastBand} {SIGNAL_LABEL[propSignal]}{coverage ? `, ${utc(coverage.time)}` : ""}
          </li>
          {#if !home}
            <li class="muted">Set your grid square in Settings to forecast from your station</li>
          {:else if coverage}
            <li><span class="swatch coverage"></span>Stronger: a usable signal more days of the month</li>
            <li class="muted">
              Model for a 100 W station: sunspot number {Math.round(coverage.r12)}{coverage.corrected_by > 0
                ? `, corrected by ${coverage.corrected_by} ionosonde${coverage.corrected_by === 1 ? "" : "s"}`
                : ""}
            </li>
            {#if mapPrefs.prop.hours === 0 && mapPrefs.layers.reports}
              <li class="shade-head">Against live reports</li>
              {#if comparison && comparison.share !== null}
                <li>
                  <span class="swatch check agreed"></span>{comparison.agreed} of {comparison.checks.length} heard where forecast open ({Math.round(
                    comparison.share * 100,
                  )}%)
                </li>
                <li><span class="swatch check missed"></span>Heard where the forecast had it closed</li>
                <li class="muted">Stations within 1,000 km of you, last 30 min</li>
              {:else}
                <li class="muted">No reports yet on {propForecastBand} from near you in the last 30 minutes</li>
              {/if}
            {/if}
          {:else}
            <li class="muted">Working out the forecast…</li>
          {/if}
          <li>
            <button class="link help-link" onclick={() => openExternal(VOACAP_URL)}>More detail: VOACAP Online</button>
          </li>
          <li class="shade-gap" aria-hidden="true"></li>
        {:else if propOn}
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
        {#if mapPrefs.layers.aurora}
          <li class="shade-head">Aurora{auroraTime ? ` forecast for ${auroraTime}` : ""}</li>
          {#if aurora && aurora.cells.length > 0}
            <li><span class="swatch aurora"></span>Possible (3% or more)</li>
            <li><span class="swatch aurora likely"></span>Likely overhead ({AURORA_LIKELY}% or more): striped</li>
            <li class="muted">Brighter towards the middle; strongest {Math.max(aurora.north_max, aurora.south_max)}%</li>
          {:else if aurora?.error}
            <li class="muted">Can't fetch the forecast: {aurora.error}</li>
          {:else}
            <li class="muted">{aurora ? "None forecast" : "Fetching the forecast…"}</li>
          {/if}
          <li class="credit">Aurora forecast: NOAA SWPC (OVATION)</li>
          <li class="shade-gap" aria-hidden="true"></li>
        {/if}
        {#if mapPrefs.layers.muf}
          <li class="shade-head">MUF (3000 km){muf ? `, ${utc(muf.time)}` : ""}</li>
          {#if muf}
            <li><span class="swatch muf-line"></span>Line at each band's bottom edge: inside it, that band reaches 3000 km</li>
            <li class="muted">
              Built-in model, sunspot number {Math.round(muf.r12)}{muf.corrected_by > 0
                ? `, corrected by ${muf.corrected_by} ionosonde${muf.corrected_by === 1 ? "" : "s"}`
                : ""}; highest {Math.round(Math.max(...muf.grid.values))} MHz
            </li>
          {:else}
            <li class="muted">Working out the map…</li>
          {/if}
          <li class="shade-gap" aria-hidden="true"></li>
        {/if}
        {#if mapPrefs.layers.drap}
          <li class="shade-head">Absorption{drap?.valid_at ? `, ${drap.valid_at}` : ""}</li>
          {#if drap?.grid}
            <li><span class="swatch absorption"></span>Stronger: absorbing higher (1 to 20 MHz and up)</li>
            {#if drap.xray}<li class="muted">X-rays: {drap.xray}</li>{/if}
            {#if drap.proton}<li class="muted">Protons: {drap.proton}</li>{/if}
            {#if drap.recovery && drap.max >= 5}<li class="muted">Recovery: {drap.recovery}</li>{/if}
          {:else if drap?.error}
            <li class="muted">Can't fetch the map: {drap.error}</li>
          {:else}
            <li class="muted">Fetching the map…</li>
          {/if}
          <li class="credit">Absorption: NOAA SWPC (D-RAP)</li>
          <li class="shade-gap" aria-hidden="true"></li>
        {/if}
        {#if mapPrefs.layers.ionosondes}
          <li class="shade-head">Ionosondes</li>
          {#if ionosondes && liveIonosondes.length > 0}
            <li><span class="swatch ionosonde"></span>Latest foF2 (MHz) beside each</li>
            <li class="muted">
              {liveIonosondes.length} reporting in the last {IONOSONDE_MAX_AGE_MIN} min{#if ionosondes.stations.length > liveIonosondes.length};
                {ionosondes.stations.length - liveIonosondes.length} silent, not shown{/if}
            </li>
          {:else if ionosondes && ionosondes.stations.length > 0}
            <li class="muted">None has reported in the last {IONOSONDE_MAX_AGE_MIN} minutes</li>
          {:else if ionosondes?.error}
            <li class="muted">Can't fetch the readings: {ionosondes.error}</li>
          {:else}
            <li class="muted">Fetching the readings…</li>
          {/if}
          <li class="credit">Ionosonde data: GIRO and station operators, via KC2G</li>
          <li class="shade-gap" aria-hidden="true"></li>
        {/if}
        {#if zoneKey}
          {#if mapPrefs.labels.cqZones && mapPrefs.shade.kind !== "cq"}
            <li><span class="swatch zone-line cq"></span>CQ zone boundary</li>
          {/if}
          {#if mapPrefs.labels.ituZones && mapPrefs.shade.kind !== "itu"}
            <li><span class="swatch zone-line itu"></span>ITU zone boundary</li>
          {/if}
          {#if mapPrefs.labels.iaruRegions}
            <li><span class="swatch zone-line iaru"></span>IARU region boundary</li>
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
        {#if beam !== null}
          <li><span class="swatch beam"></span>Where the beam points</li>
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
