<!--
  A world map, drawn on a canvas, in one of two projections:

  - Mercator: drag to move it (sideways turns the globe, so any longitude can be in the
    middle), scroll or pinch to zoom about the pointer, double-click to zoom in
    (Shift+double-click to zoom out). With the map focused, the arrow keys move it, + and -
    zoom, and Home asks the parent to re-centre it.
  - Azimuthal equidistant, centred on the station: every place at its true distance and
    bearing from the station, so great circles from it are straight lines and a beam heading
    reads off the bearing ring round the edge. The edge of the world is the antipode. It
    only zooms (about the station): scroll, double-click, + and -, and Home for the whole
    world again.

  Layers, drawn bottom to top: sea, graticule, land and borders, night and twilight with the
  greyline, the aurora forecast, Maidenhead grid (fields, squares and subsquares, each
  optional, with or without their names), distance rings, the labels (zone boundaries and
  numbers, the equator, tropics and polar circles, and country and entity names and prefixes),
  propagation heat and links, the beam, paths and points, the path to the pointer, and the
  station; on the azimuthal map, the bearing ring round it all.

  Propagation heat is coloured by band (--band-160m to --band-2m): a soft glow at each end of
  every reported path, brighter for a stronger and fresher report, with a line between
  stations heard in the last few minutes. The band is named in the key and the readout.

  Points come from any source (see MapPoint in @shacksuite/ui). Nothing is told by colour
  alone, so the map reads for people with colour blindness and in print:
  - shape says where a point came from: circle a cluster spot, diamond a station WSJT-X heard,
    square a station in the log, triangle a station that reported hearing you to PSK Reporter;
  - colour and size say how much a station is needed, coloured by tier as in the lists:
    largest for a new country
    (always labelled), smallest for one already worked;
  - log stations share one colour: solid when confirmed, hollow when not;
  - PSK Reporter triangles share one colour, larger for a stronger signal;
  - a dashed ring means the position is only the middle of the station's country.
  Every mark sits on a solid ring of the halo colour, so it has the same background to stand
  out against over land, sea and night. The colours are checked by
  clients/logbook/scripts/check-colours.mjs.

  Coastlines come bundled with the app (see worldData.ts): the map needs no internet and no
  tile server. It will move to frontend/shack-ui once a second client needs it.
-->
<script lang="ts">
  import { onMount } from "svelte";
  import {
    geoAzimuthalEquidistant,
    geoCentroid,
    geoCircle,
    geoContains,
    geoGraticule,
    geoMercator,
    geoPath,
    type GeoPermissibleObjects,
  } from "d3-geo";
  import {
    antipode,
    clampView,
    destination,
    EARTH_RADIUS_KM,
    latLonToLocator,
    locatorBounds,
    panView,
    pointAt,
    subsolarPoint,
    viewScale,
    zoomViewAt,
    type LatLon,
    type MapPoint,
    type MapTone,
    type Tier,
    type MercatorView,
    lonOverlap,
    type Heat,
    type HeatCell,
    type AuroraMap,
    AURORA_LIKELY,
    type Grid,
    type Ionosonde,
    type ReportCheck,
    contours,
    fieldStrength,
    MUF_LEVELS,
    atBearing,
    azRingRadius,
    azRingsKm,
    azScale,
    clampAzZoom,
    compassPoint,
    formatLatitudeDM,
    namedParallels,
    CONTINENTS,
    DATE_LINE,
    densify,
    dipEquator,
    formatEdgeDegrees,
    graticuleStep,
    ITU_SEA_LINES,
    REGION_LABELS,
    type Polyline,
  } from "@shacksuite/ui";
  import { loadCoarseWorld, loadDetailedWorld, type WorldShapes } from "./worldData";
  import type { GridLines, MapLabels, MapLayers, ShadeKind } from "./prefs.svelte";
  import { loadCountryLabels, loadEntityLabels, loadStateLabels, type PlaceLabel } from "./placeLabels";
  import {
    boundsMeet,
    loadEntities,
    loadEntityDots,
    loadFineWorld,
    loadIaruLand,
    loadRegions,
    type IaruLand,
    loadZones,
    type Area,
    type AreaSet,
    type EntityDot,
    type FineWorld,
    type ZoneSets,
  } from "./shadeData";

  interface Props {
    /** What the map shows; the map changes it as the user drags and zooms. */
    view: MercatorView;
    layers: MapLayers;
    /** Which grid levels the Grid layer draws, and whether they are named. */
    gridLines?: GridLines;
    /** Names and lines written on the map. */
    labels?: MapLabels;
    /** The station, if its grid square is known. */
    home?: LatLon | null;
    homeLabel?: string;
    /** What to plot. */
    points?: MapPoint[];
    /** The time the night shading is drawn for. */
    now?: Date;
    /** The place under the pointer, or null when the pointer is off the map. */
    hover?: LatLon | null;
    /** The point under the pointer, if any. */
    hoverPoint?: MapPoint | null;
    /** Called when the user presses Home with the map focused. */
    onrecentre?: () => void;
    /** Which points do something when clicked (they get a pointing-hand cursor). */
    clickable?: (point: MapPoint) => boolean;
    /** Called when a clickable point is clicked (not dragged). */
    onpointclick?: (point: MapPoint) => void;
    /** Called on a right-click on any point: the station menu. */
    onpointmenu?: (point: MapPoint, event: MouseEvent) => void;
    /** A right-click on the map with no station under the pointer: the place there. */
    onplacemenu?: (place: LatLon, event: MouseEvent) => void;
    /** The station being worked in WSJT-X: drawn with a bold, moving path. */
    working?: Marked | null;
    /** Stations calling us in WSJT-X: each gets a pulsing ring. */
    calling?: Marked[];
    /** Changes when a box over the map moves, so labels are laid out again around it. */
    overlayVersion?: number;
    /** Shading of what the log has worked and confirmed, if any. */
    shade?: Shading | null;
    /** The shaded area under the pointer, in words ("Japan: confirmed"), or null. */
    hoverArea?: string | null;
    /** Propagation heat and links, if the layer is on. */
    heat?: Heat | null;
    /** The heat cells under the pointer. */
    hoverHeat?: HeatCell[];
    /** Mercator, or azimuthal equidistant centred on the station (which needs `home`). */
    projection?: "mercator" | "azimuthal";
    /** The azimuthal map's zoom: 1 shows the whole world. */
    azZoom?: number;
    /** Where the beam points (degrees from true north), from the rotator, if known. */
    beam?: number | null;
    /** The aurora forecast, if the layer is on. */
    aurora?: AuroraMap | null;
    /** NOAA's D-region absorption map (highest frequency losing 1 dB), if the layer is on. */
    absorption?: Grid | null;
    /** The forecast chance of a usable signal on one band from the station, if shown. */
    coverage?: Grid | null;
    /** The MUF(3000) map, drawn as lines at the bottom of each band, if the layer is on. */
    muf?: Grid | null;
    /** Ionosondes and their latest readings, if the layer is on. */
    ionosondes?: Ionosonde[];
    /** Live reports set against the coverage forecast: filled where it agreed, hollow with
     *  a cross where it didn't. */
    checks?: ReportCheck[];
    /** The live report under the pointer (bindable), when no station point is. */
    hoverCheck?: ReportCheck | null;
    /** Called on a right-click on a live report. */
    oncheckmenu?: (check: ReportCheck, event: MouseEvent) => void;
  }

  /** What to shade, and the keys worked and confirmed (as the server's award map gives them:
   *  entity prefixes, zone numbers, `US-NV`, `RF80` and `RF80lm`, island references). */
  export interface Shading {
    kind: Exclude<ShadeKind, "none">;
    worked: Set<string>;
    confirmed: Set<string>;
    /** Six-character squares, for `squares`. */
    subWorked?: Set<string>;
    subConfirmed?: Set<string>;
    /** Islands, for `islands`: where each was worked. */
    islands?: { reference: string; lat: number; lon: number; confirmed: boolean }[];
  }

  /** A station to pick out on the map. */
  export interface Marked {
    call: string;
    lat: number;
    lon: number;
  }

  let {
    view = $bindable(),
    layers,
    gridLines = { fields: true, squares: true, subsquares: true, labels: true },
    labels = {
      countries: false,
      entities: false,
      prefixes: false,
      parallels: false,
      cqZones: false,
      ituZones: false,
      iaruRegions: false,
      continents: false,
      states: false,
      magneticEquator: false,
      dateLine: false,
      antipode: false,
      coordinates: false,
    },
    home = null,
    homeLabel = "",
    points = [],
    now = new Date(),
    hover = $bindable(null),
    hoverPoint = $bindable(null),
    onrecentre,
    clickable = () => false,
    onpointclick,
    onpointmenu,
    onplacemenu,
    working = null,
    calling = [],
    overlayVersion = 0,
    shade = null,
    hoverArea = $bindable(null),
    heat = null,
    hoverHeat = $bindable([]),
    projection = "mercator",
    azZoom = $bindable(1),
    beam = null,
    aurora = null,
    absorption = null,
    coverage = null,
    muf = null,
    ionosondes = [],
    checks = [],
    hoverCheck = $bindable(null),
    oncheckmenu,
  }: Props = $props();

  /** The azimuthal map is drawn only with a station to centre it on. */
  const azimuthal = $derived(projection === "azimuthal" && home !== null);
  /** How wide a beam is drawn (degrees): a typical three-element Yagi's half-power width. */
  const BEAM_WIDTH = 60;

  /** People who ask for less motion get the same marks standing still. */
  let reducedMotion = $state(false);
  onMount(() => {
    const query = matchMedia("(prefers-reduced-motion: reduce)");
    reducedMotion = query.matches;
    const changed = (e: MediaQueryListEvent) => (reducedMotion = e.matches);
    query.addEventListener("change", changed);
    return () => query.removeEventListener("change", changed);
  });

  // While something moves (the path being worked, a caller's ring), redraw about 25 times a
  // second, over the cached layers; otherwise only when something changes.
  $effect(() => {
    if ((!working && calling.length === 0) || reducedMotion) return;
    let last = 0;
    let id = 0;
    const tick = (t: number) => {
      if (t - last >= 40) {
        last = t;
        draw();
      }
      id = requestAnimationFrame(tick);
    };
    id = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(id);
  });

  /** Where the pointer went down, to tell a click from a drag. */
  let pressedAt: { x: number; y: number } | null = null;
  const pointing = $derived(hoverPoint !== null && clickable(hoverPoint));

  const RING_KM = [2500, 5000, 10000, 15000];
  /** Night shading is laid in four bands: below the horizon, and below civil (6°),
   *  nautical (12°) and astronomical (18°) twilight. Each adds to the darkness. */
  const TWILIGHT_DEPRESSIONS = [0, 6, 12, 18];

  let box: HTMLDivElement;
  let canvas: HTMLCanvasElement;
  let width = $state(0);
  let height = $state(0);
  let coarse = $state<WorldShapes | null>(null);
  let detailed = $state<WorldShapes | null>(null);
  /** True while the user is dragging or zooming, when the coarse coastline is drawn for speed. */
  let moving = $state(false);
  let movingTimer: ReturnType<typeof setTimeout> | undefined;
  let drag = $state<{ x: number; y: number; id: number } | null>(null);
  let themeVersion = $state(0);

  // Award areas and the detailed coastline, loaded the first time they are wanted.
  let entitiesCoarse = $state.raw<AreaSet | null>(null);
  let entitiesDetail = $state.raw<AreaSet | null>(null);
  let entityDots = $state.raw<EntityDot[]>([]);
  let zoneSets = $state.raw<ZoneSets | null>(null);
  let regionSet = $state.raw<AreaSet | null>(null);
  let fine = $state.raw<FineWorld | null>(null);
  let countryLabels = $state.raw<PlaceLabel[]>([]);
  let entityLabels = $state.raw<PlaceLabel[]>([]);
  let stateLabels = $state.raw<PlaceLabel[]>([]);
  let iaruLand = $state.raw<IaruLand | null>(null);
  /** The dip equator, worked out once a day. */
  let dipLine: { day: number; line: Polyline } | null = null;
  function magneticEquatorLine(): Polyline {
    const day = Math.floor(now.getTime() / 86_400_000);
    if (dipLine?.day !== day) dipLine = { day, line: dipEquator(now, 2) };
    return dipLine.line;
  }
  /** From this zoom in, land is drawn from the detailed (1:10m) data, with DXCC borders. */
  const FINE_ZOOM = 5;

  $effect(() => {
    const kind = shade?.kind;
    if (kind === "dxcc") {
      void loadEntities("coarse").then((a) => (entitiesCoarse = a));
      void loadEntities("detail").then((a) => (entitiesDetail = a));
      void loadEntityDots().then((d) => (entityDots = d));
    } else if (kind === "cq" || kind === "itu") {
      void loadZones().then((z) => (zoneSets = z));
    } else if (kind === "regions") {
      void loadRegions().then((r) => (regionSet = r));
    }
  });
  $effect(() => {
    if (view.zoom >= FINE_ZOOM && !fine) void loadFineWorld().then((w) => (fine = w));
  });
  // The labels' data, likewise.
  $effect(() => {
    if (labels.countries && countryLabels.length === 0) void loadCountryLabels().then((l) => (countryLabels = l));
    if ((labels.entities || labels.prefixes) && entityLabels.length === 0) {
      void loadEntityLabels().then((l) => (entityLabels = l));
    }
    if ((labels.cqZones || labels.ituZones) && !zoneSets) void loadZones().then((z) => (zoneSets = z));
    if (labels.states) {
      if (!regionSet) void loadRegions().then((r) => (regionSet = r));
      if (stateLabels.length === 0) void loadStateLabels().then((l) => (stateLabels = l));
    }
    if (labels.iaruRegions && !iaruLand) void loadIaruLand().then((l) => (iaruLand = l));
  });

  function settleSoon() {
    moving = true;
    clearTimeout(movingTimer);
    movingTimer = setTimeout(() => (moving = false), 180);
  }

  onMount(() => {
    void loadCoarseWorld().then((w) => (coarse = w));
    void loadDetailedWorld().then((w) => (detailed = w));

    const resize = new ResizeObserver(([entry]) => {
      if (!entry) return;
      width = Math.round(entry.contentRect.width);
      height = Math.round(entry.contentRect.height);
    });
    resize.observe(box);

    // Redraw in the new colours when the theme changes (see theme.svelte.ts).
    const recolour = new MutationObserver(() => themeVersion++);
    recolour.observe(document.documentElement, { attributes: true, attributeFilter: ["data-theme"] });

    return () => {
      resize.disconnect();
      recolour.disconnect();
      clearTimeout(movingTimer);
    };
  });

  // Keep the view valid for the box (for instance after the window is made taller).
  $effect(() => {
    if (width === 0 || height === 0 || azimuthal) return;
    const fixed = clampView(view, width, height);
    if (fixed.centreLon !== view.centreLon || fixed.centreY !== view.centreY || fixed.zoom !== view.zoom) {
      view = fixed;
    }
  });

  // Redraw when anything drawn changes, at most once per frame. Only a change to what is
  // plotted, the view or the boxes over the map draws the marks again; the pointer moving
  // just redraws over the cached layers.
  let frame = 0;
  $effect(() => {
    void [view, layers.greyline, layers.grid, layers.rings, layers.paths, home, homeLabel, points, now];
    void [width, height, coarse, detailed, moving, themeVersion, working, calling, overlayVersion];
    void [shade, entitiesCoarse, entitiesDetail, entityDots, zoneSets, regionSet, fine, heat];
    void [azimuthal, azZoom, beam, aurora, layers.aurora, absorption, coverage, muf, ionosondes, checks];
    void [JSON.stringify(gridLines), JSON.stringify(labels), countryLabels, entityLabels, stateLabels, iaruLand];
    marksDirty = true;
    cancelAnimationFrame(frame);
    frame = requestAnimationFrame(draw);
    return () => cancelAnimationFrame(frame);
  });
  $effect(() => {
    void [hover, hoverPoint, hoverCheck, drag];
    cancelAnimationFrame(frame);
    frame = requestAnimationFrame(draw);
  });

  // ------------------------------------------------------------------------------------------
  // Drawing

  /** The theme's colours, read from the page once per theme: reading styles every frame
   *  makes the browser work out the whole page's styles again. */
  let colourCache: { version: number; colours: ReturnType<typeof readColours> } | null = null;
  function colours() {
    if (!colourCache || colourCache.version !== themeVersion) colourCache = { version: themeVersion, colours: readColours() };
    return colourCache.colours;
  }

  function readColours() {
    const css = getComputedStyle(canvas);
    const v = (name: string) => css.getPropertyValue(name).trim();
    return {
      seaTop: v("--map-sea-top"),
      seaBottom: v("--map-sea-bottom"),
      land: v("--map-land"),
      coast: v("--map-coast"),
      border: v("--map-border"),
      graticule: v("--map-graticule"),
      night: v("--map-night"),
      terminator: v("--map-terminator"),
      sun: v("--map-sun"),
      grid: v("--map-grid"),
      gridLabel: v("--map-grid-label"),
      place: v("--map-place"),
      prefix: v("--map-prefix"),
      parallel: v("--map-parallel"),
      zone: v("--map-zone"),
      magnetic: v("--map-magnetic"),
      iaru: v("--map-iaru"),
      ring: v("--map-ring"),
      aurora: v("--map-aurora"),
      muf: v("--map-muf"),
      absorption: v("--map-absorption"),
      coverage: v("--map-coverage"),
      ionosonde: v("--map-ionosonde"),
      compass: v("--map-compass"),
      bg: v("--bg"),
      halo: v("--map-halo"),
      needed: v("--map-needed"),
      newCall: v("--map-new-call"),
      worked: v("--map-worked"),
      log: v("--map-log"),
      psk: v("--map-psk"),
      tiers: {
        dxcc: v("--tier-dxcc"),
        dxcc_unconfirmed: v("--tier-dxcc-unconfirmed"),
        slot: v("--tier-slot"),
        award: v("--tier-award"),
        new_call: v("--tier-new-call"),
        worked: v("--tier-worked"),
        confirmed: v("--tier-worked"),
      } as Record<Tier, string>,
      shadeWorked: v("--shade-worked"),
      shadeConfirmed: v("--shade-confirmed"),
      shadeLine: v("--shade-line"),
      band: (b: string) => v(`--band-${b}`) || v("--muted"),
      accent: v("--accent"),
      ok: v("--ok"),
      warn: v("--warn"),
      muted: v("--muted"),
      text: v("--text"),
      sans: v("--sans") || "sans-serif",
      mono: v("--mono") || "monospace",
    };
  }
  type Colours = ReturnType<typeof colours>;

  /** A point's colour: by tier, as in the lists, for spots and stations heard; otherwise by
   *  its tone (the log, PSK Reporter). */
  function pointColour(point: MapPoint, c: Colours): string {
    return point.tier ? c.tiers[point.tier] || toneColour(point.tone, c) : toneColour(point.tone, c);
  }

  function toneColour(tone: MapTone, c: Colours): string {
    switch (tone) {
      case "needed":
        return c.needed;
      case "new_call":
        return c.newCall;
      case "confirmed":
      case "logged":
        return c.log;
      case "report":
        return c.psk;
      default:
        return c.worked;
    }
  }

  /** Marks are sized by how much the station is needed, so size backs up colour. */
  function radius(point: MapPoint, crowded: boolean): number {
    if (point.source === "log") return crowded ? 3.6 : 4.6;
    return [5.5, 5, 4, 3][point.rank] ?? 3;
  }

  /** The map drawn without marks, and what it was drawn for (see `draw`). */
  let base: HTMLCanvasElement | null = null;
  let lastBaseKey = "";
  /** Bumped when the shading or its data changes, so the background is drawn again. */
  let shadeVersion = 0;
  $effect(() => {
    void [shade, entitiesCoarse, entitiesDetail, entityDots, zoneSets, regionSet];
    shadeVersion++;
  });

  /** Where each point was drawn last time, for finding the one under the pointer. */
  let drawn: { point: MapPoint; x: number; y: number }[] = [];
  /** Where the live reports were last drawn, for pointing at them. */
  let drawnChecks: { check: ReportCheck; x: number; y: number }[] = [];

  /** Traces a point's mark: circle for a cluster spot, diamond for WSJT-X, square for the log,
   *  triangle for a PSK Reporter receiver. */
  function mark(ctx: CanvasRenderingContext2D, point: MapPoint, x: number, y: number, r: number) {
    ctx.beginPath();
    if (point.source === "wsjtx") {
      const d = r * 1.35;
      ctx.moveTo(x, y - d);
      ctx.lineTo(x + d, y);
      ctx.lineTo(x, y + d);
      ctx.lineTo(x - d, y);
      ctx.closePath();
    } else if (point.source === "log") {
      ctx.rect(x - r * 0.9, y - r * 0.9, r * 1.8, r * 1.8);
    } else if (point.source === "pskreporter") {
      // An upward triangle, its area close to the circle's.
      const d = r * 1.45;
      ctx.moveTo(x, y - d);
      ctx.lineTo(x + d * 0.92, y + d * 0.6);
      ctx.lineTo(x - d * 0.92, y + d * 0.6);
      ctx.closePath();
    } else {
      ctx.arc(x, y, r, 0, 2 * Math.PI);
    }
  }

  /** Text with a dark (or light) outline, so it reads over land, sea and night alike. */
  /** Where the boxes laid over the map are, in canvas pixels, with a little room around them.
   *  They are the map stage's children marked `data-map-overlay`. */
  function overlayBoxes(): [number, number, number, number][] {
    const stage = box?.parentElement;
    if (!stage || !box) return [];
    const origin = box.getBoundingClientRect();
    const pad = 4;
    return [...stage.querySelectorAll<HTMLElement>("[data-map-overlay]")].map((el) => {
      const r = el.getBoundingClientRect();
      return [r.left - origin.left - pad, r.top - origin.top - pad, r.width + 2 * pad, r.height + 2 * pad];
    });
  }

  function label(ctx: CanvasRenderingContext2D, text: string, x: number, y: number, fill: string, halo: string) {
    ctx.lineJoin = "round";
    ctx.lineWidth = 3;
    ctx.strokeStyle = halo;
    ctx.strokeText(text, x, y);
    ctx.fillStyle = fill;
    ctx.fillText(text, x, y);
  }

  function draw() {
    if (!canvas || width === 0 || height === 0) return;
    const dpr = window.devicePixelRatio || 1;
    if (canvas.width !== Math.round(width * dpr) || canvas.height !== Math.round(height * dpr)) {
      canvas.width = Math.round(width * dpr);
      canvas.height = Math.round(height * dpr);
    }
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    const c = colours();

    const scale = currentScale();
    // Zoomed out on a wide screen the whole (Mercator) world is narrower than the box, so it
    // is drawn again either side, as many times as it takes to fill the width.
    const worldWidth = 2 * Math.PI * scale;
    const copies = azimuthal || worldWidth >= width - 1 ? 0 : Math.ceil((width / 2 - worldWidth / 2) / worldWidth);
    const offsets: number[] = [];
    for (let k = -copies; k <= copies; k++) offsets.push(k * worldWidth);

    const projectionAt = (offset: number, target: CanvasRenderingContext2D = ctx) => {
      const projection = makeProjection(offset);
      const path = geoPath(projection, target);
      const shape = (o: GeoPermissibleObjects) => {
        target.beginPath();
        path(o);
      };
      const project = (p: LatLon) => projection([p.lon, p.lat]);
      const invert = (xy: [number, number]) => projection.invert?.(xy) ?? null;
      return { shape, project, invert };
    };

    // The map itself (sea, land, night, grid and rings) changes only when the view, the
    // layers or the time does, so it is drawn once into a background and reused; each frame
    // then only draws the marks, paths and labels over it. This keeps the moving path and
    // the callers' rings cheap.
    // Zoomed in, the detailed coastline is kept while the map moves too (only the pieces in
    // view are drawn then): the coarse one would turn a bay into a straight line, and a whole
    // coast into a few great triangles, for as long as the map is moving.
    const useFine = fine !== null && view.zoom >= FINE_ZOOM;
    const world = (moving ? coarse : detailed) ?? coarse ?? detailed;
    const baseKey = JSON.stringify([
      useFine,
      shadeVersion,
      canvas.width,
      canvas.height,
      view,
      layers.greyline,
      layers.grid,
      layers.rings,
      home?.lat,
      home?.lon,
      Math.floor(now.getTime() / 60_000),
      themeVersion,
      world === coarse,
      useFine && moving,
      azimuthal,
      azZoom,
      auroraVersion,
      layers.aurora,
      fieldsVersion,
      gridLines,
      labels,
      countryLabels.length,
      entityLabels.length,
      zoneSets !== null,
      stateLabels.length,
      regionSet !== null,
      iaruLand !== null,
      // The labels keep clear of the boxes over the map.
      anyLabels() ? overlayVersion : 0,
    ]);
    if (!base || baseKey !== lastBaseKey) {
      base ??= document.createElement("canvas");
      base.width = canvas.width;
      base.height = canvas.height;
      const backdrop = base.getContext("2d");
      if (!backdrop) return;
      lastBaseKey = baseKey;
      {
        const ctx = backdrop;
        ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
        // Sea. The azimuthal world is a disc, inside the bearing ring: outside it is the
        // page's own background.
        const sea = ctx.createLinearGradient(0, 0, 0, height);
        sea.addColorStop(0, c.seaTop);
        sea.addColorStop(1, c.seaBottom);
        if (azimuthal) {
          ctx.fillStyle = c.bg;
          ctx.fillRect(0, 0, width, height);
          ctx.save();
          ctx.beginPath();
          ctx.arc(azCx(), azCy(), discRadius(), 0, 2 * Math.PI);
          ctx.clip();
        }
        ctx.fillStyle = sea;
        ctx.fillRect(0, 0, width, height);
        for (const offset of offsets) {
          const { shape, project } = projectionAt(offset, backdrop);
          // Graticule, when the grid's fields aren't standing in for it
          if (!(layers.grid && gridLines.fields)) {
            // Every 15°, or with the latitude and longitude figures on the flat map, at their
            // spacing, so each figure names a line.
            const step = labels.coordinates && !azimuthal ? graticuleStep((scale * Math.PI) / 180) : 15;
            shape(geoGraticule().step([step, step]).precision(Math.min(2.5, step))());
            ctx.strokeStyle = c.graticule;
            ctx.lineWidth = 1;
            ctx.stroke();
          }

          // Land: the detailed coastline and DXCC borders when zoomed in, else Natural Earth's
          // 1:50m countries (1:110m while moving).
          const ground = useFine && fine ? fine : world;
          if (useFine && fine && moving) {
            // West, south, east and north edges of the view, in degrees.
            let [w, e, s, n] = visibleBounds();
            if (!azimuthal) {
              const span = (width / 2 / scale) * (180 / Math.PI);
              const { invert } = projectionAt(offset, backdrop);
              s = invert([0, height])?.[1] ?? -90;
              n = invert([0, 0])?.[1] ?? 90;
              w = view.centreLon - span - (offset / scale) * (180 / Math.PI);
              e = w + 2 * span;
            }
            const visible = fine.parts.filter(
              ({ box }) => box[1] <= n && box[3] >= s && lonOverlap(box[0], box[2], w, e),
            );
            for (const part of visible) {
              shape(part.shape);
              ctx.fillStyle = c.land;
              ctx.fill();
              ctx.strokeStyle = c.coast;
              ctx.lineWidth = 0.8;
              ctx.stroke();
            }
          } else if (ground) {
            const world = ground;
            shape(world.land);
            ctx.fillStyle = c.land;
            ctx.fill();
            shape(world.coast);
            ctx.strokeStyle = c.coast;
            ctx.lineWidth = 0.8;
            ctx.stroke();
            shape(world.borders);
            ctx.strokeStyle = c.border;
            ctx.lineWidth = 0.6;
            ctx.stroke();
          }

          // What the log has worked and confirmed
          if (shade) drawShade(ctx, c, shape, project, scale);

          // Night, twilight and the greyline
          if (layers.greyline) {
            const sun = subsolarPoint(now);
            const dark = antipode(sun);
            ctx.fillStyle = c.night;
            for (const depression of TWILIGHT_DEPRESSIONS) {
              shape(geoCircle().center([dark.lon, dark.lat]).radius(90 - depression)());
              ctx.fill();
            }
            // The terminator: a soft glow for the greyline, then a fine line along it.
            // Stroked as a line, not a shape: an outlined shape would also outline the edge where
            // the projection cuts it at the far side of the world, which shows between copies.
            const terminator = geoCircle().center([dark.lon, dark.lat]).radius(90)();
            shape({ type: "LineString", coordinates: terminator.coordinates[0] ?? [] });
            ctx.strokeStyle = c.terminator;
            ctx.globalAlpha = 0.18;
            ctx.lineWidth = Math.min(18, 5 * Math.sqrt(view.zoom));
            ctx.stroke();
            ctx.globalAlpha = 0.7;
            ctx.lineWidth = 1;
            ctx.stroke();
            ctx.globalAlpha = 1;

            const s = project(sun);
            if (s && s[1] > -40 && s[1] < height + 40) {
              const r = 22;
              const glow = ctx.createRadialGradient(s[0], s[1], 0, s[0], s[1], r);
              glow.addColorStop(0, c.sun);
              glow.addColorStop(0.25, c.sun);
              glow.addColorStop(1, "transparent");
              ctx.fillStyle = glow;
              ctx.beginPath();
              ctx.arc(s[0], s[1], r, 0, 2 * Math.PI);
              ctx.fill();
              // A fine ring, so the sun isn't taken for a glow on the propagation layer.
              ctx.beginPath();
              ctx.arc(s[0], s[1], 7, 0, 2 * Math.PI);
              ctx.strokeStyle = c.terminator;
              ctx.lineWidth = 1.5;
              ctx.stroke();
            }
          }

          // The aurora forecast
          if (layers.aurora && aurora) drawAurora(ctx, c, project, scale, dpr);

          // Absorption, the coverage forecast and the MUF lines; ionosondes and the live
          // reports set against the forecast, above them.
          if (absorption) drawField(ctx, absorption, c.absorption, "absorption", project);
          if (coverage) drawField(ctx, coverage, c.coverage, "coverage", project);
          if (muf) drawMuf(ctx, c, shape, project);
          if (ionosondes.length) drawIonosondes(ctx, c, project);
          if (checks.length) drawChecks(ctx, c, project);
          else drawnChecks = [];

          // Maidenhead grid. Shading squares worked draws no lines of its own: they are this
          // layer's to draw, at the levels chosen.
          if (layers.grid) drawGrid(ctx, c, shape, project, scale);

          // Distance rings around the station: on the azimuthal map always, as its scale,
          // at round distances for the zoom; on the Mercator map when chosen.
          if (azimuthal && home) {
            ctx.strokeStyle = c.ring;
            ctx.lineWidth = 1;
            ctx.globalAlpha = 0.55;
            ctx.setLineDash([3, 5]);
            const radiusFor = (km: number) => (km / EARTH_RADIUS_KM) * scale;
            const rings = azRingsKm(azZoom);
            for (const km of rings) {
              ctx.beginPath();
              ctx.arc(azCx(), azCy(), radiusFor(km), 0, 2 * Math.PI);
              ctx.stroke();
            }
            // Spokes every 30°: the great circles out from the station.
            for (let b = 0; b < 360; b += 30) {
              const [x, y] = atBearing(azCx(), azCy(), b, discRadius());
              ctx.beginPath();
              ctx.moveTo(azCx(), azCy());
              ctx.lineTo(x, y);
              ctx.stroke();
            }
            ctx.setLineDash([]);
            ctx.globalAlpha = 1;
            ctx.font = `11px ${c.sans}`;
            ctx.textAlign = "center";
            ctx.textBaseline = "middle";
            for (const km of rings) {
              const [x, y] = atBearing(azCx(), azCy(), 195, radiusFor(km));
              label(ctx, km >= 1000 ? `${(km / 1000).toLocaleString()}k km` : `${km} km`, x, y, c.ring, c.halo);
            }
          } else if (layers.rings && home) {
            ctx.setLineDash([4, 4]);
            ctx.strokeStyle = c.ring;
            ctx.lineWidth = 1;
            ctx.font = `11px ${c.sans}`;
            ctx.textAlign = "center";
            ctx.textBaseline = "middle";
            for (const km of RING_KM) {
              const circle = geoCircle().center([home.lon, home.lat]).radius((km / EARTH_RADIUS_KM) * (180 / Math.PI))();
              shape({ type: "LineString", coordinates: circle.coordinates[0] ?? [] });
              ctx.stroke();
            }
            ctx.setLineDash([]);
            for (const km of RING_KM) {
              const at = project(destination(home, 45, km));
              if (at) label(ctx, `${(km / 1000).toLocaleString()}k km`, at[0], at[1], c.ring, c.halo);
            }
          }
        }
        // Names and their lines, laid out together over every copy of the world
        if (anyLabels()) drawLabels(ctx, c, offsets, projectionAt, scale);
        if (azimuthal) {
          ctx.restore();
          drawCompass(ctx, c);
        }
      }
    }
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.drawImage(base, 0, 0);
    // On the azimuthal map everything else stays inside the bearing ring.
    if (azimuthal) {
      ctx.save();
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      ctx.beginPath();
      ctx.arc(azCx(), azCy(), discRadius(), 0, 2 * Math.PI);
      ctx.clip();
      ctx.setTransform(1, 0, 0, 1, 0, 0);
    }
    if (heat) {
      const layer = heatLayer(c, offsets, projectionAt, dpr);
      if (layer) ctx.drawImage(layer, 0, 0);
    }
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);

    // The marks, their paths and labels change only when what is plotted, the view or the
    // overlays do, so they are drawn once into two layers (paths underneath, marks and labels
    // on top) and reused. Every frame then only adds what moves or follows the pointer: the
    // path to the station being worked, a caller's pulse, and the path to the pointer.
    if (marksDirty || !marksBelow || marksBelow.width !== canvas.width || marksBelow.height !== canvas.height) {
      renderMarks(c, offsets, projectionAt, dpr);
      marksDirty = false;
    }
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    if (marksBelow) ctx.drawImage(marksBelow, 0, 0);
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    drawLive(ctx, c, offsets, projectionAt, "below");
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    if (marksAbove) ctx.drawImage(marksAbove, 0, 0);
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    drawLive(ctx, c, offsets, projectionAt, "above");
    if (azimuthal) ctx.restore();
  }

  // ------------------------------------------------------------------------------------------
  // Projections

  /** Pixels per radian: of longitude at the equator (Mercator), or of distance from the
   *  station (azimuthal). */
  function currentScale(): number {
    return azimuthal ? azScale(azZoom, width, azHeight()) : viewScale(view, width, height);
  }

  /** The projection for the current view, shifted sideways by `offset` pixels (the Mercator
   *  world repeated across a wide screen). */
  function makeProjection(offset = 0) {
    const scale = currentScale();
    if (azimuthal && home) {
      // Centred on the station, north up. Clipped just short of the antipode, which would
      // otherwise be the whole edge of the disc at once.
      return geoAzimuthalEquidistant()
        .rotate([-home.lon, -home.lat])
        .scale(scale)
        .translate([azCx(), azCy()])
        .clipAngle(179.9)
        .precision(0.4);
    }
    return geoMercator()
      .rotate([-view.centreLon, 0])
      .scale(scale)
      .translate([width / 2 + offset, height / 2 + view.centreY * scale])
      .precision(0.4);
  }

  /** Room kept below the azimuthal map for the readout laid over the bottom of the map, so
   *  it doesn't hide the bearing ring. */
  const AZ_BOTTOM_ROOM = 34;
  function azHeight(): number {
    return Math.max(80, height - AZ_BOTTOM_ROOM);
  }
  /** The middle of the azimuthal map: where the station is. */
  function azCx(): number {
    return width / 2;
  }
  function azCy(): number {
    return azHeight() / 2;
  }

  /** The azimuthal map's visible disc: the whole world, or the bearing ring once zoomed in
   *  past it. */
  function discRadius(): number {
    return Math.min(Math.PI * currentScale(), azRingRadius(width, azHeight()));
  }

  /** The place under a pixel, or null off the map (outside the azimuthal disc). */
  function placeAt(x: number, y: number): LatLon | null {
    if (!azimuthal) return pointAt(view, width, height, x, y);
    if (Math.hypot(x - azCx(), y - azCy()) > discRadius()) return null;
    const at = makeProjection().invert?.([x, y]);
    return at ? { lat: at[1], lon: ((((at[0] + 180) % 360) + 360) % 360) - 180 } : null;
  }

  /** The bearing ring round the azimuthal map: a tick every 5°, longer every 10°, figures
   *  every 30° and the four cardinal points. */
  function drawCompass(ctx: CanvasRenderingContext2D, c: Colours) {
    const cx = azCx();
    const cy = azCy();
    const r = azRingRadius(width, azHeight());
    ctx.beginPath();
    ctx.arc(cx, cy, r, 0, 2 * Math.PI);
    ctx.strokeStyle = c.compass;
    ctx.lineWidth = 1.5;
    ctx.stroke();
    ctx.lineWidth = 1;
    for (let b = 0; b < 360; b += 5) {
      const long = b % 30 === 0 ? 9 : b % 10 === 0 ? 6 : 3;
      const [x0, y0] = atBearing(cx, cy, b, r);
      const [x1, y1] = atBearing(cx, cy, b, r + long);
      ctx.beginPath();
      ctx.moveTo(x0, y0);
      ctx.lineTo(x1, y1);
      ctx.stroke();
    }
    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    ctx.fillStyle = c.compass;
    for (let b = 0; b < 360; b += 30) {
      const point = compassPoint(b);
      ctx.font = point ? `700 13px ${c.sans}` : `11px ${c.mono}`;
      const [x, y] = atBearing(cx, cy, b, r + 19);
      ctx.fillText(point ?? String(b).padStart(3, "0"), x, y);
    }
  }

  /** The aurora forecast, as a soft glow: each one-degree cell a fuzzy spot, fainter for a
   *  lower chance, so the oval shades smoothly at any zoom and brightens towards its middle.
   *  Where aurora is likely to be seen overhead (10 % or more) it is also striped like
   *  curtains, which tells it from the round propagation glows by pattern as well as
   *  colour. */
  function drawAurora(
    ctx: CanvasRenderingContext2D,
    c: Colours,
    project: (p: LatLon) => [number, number] | null,
    scale: number,
    dpr: number,
  ) {
    if (!aurora) return;
    const perDegree = (scale * Math.PI) / 180;
    const glow = sprite(c.aurora);
    const mask = sprite("#ffffff");
    let likely: CanvasRenderingContext2D;
    [auroraLikely, likely] = layerContext(auroraLikely, dpr);
    let anyLikely = false;
    for (const [lon, lat, chance] of aurora.cells) {
      if (lon === undefined || lat === undefined || chance === undefined) continue;
      const p = project({ lat, lon });
      if (!p) continue;
      // Each spot reaches well past its neighbours, so they blend into one glow. A degree of
      // latitude is longer on screen towards the poles on the Mercator map, so there the
      // spots are drawn taller than wide.
      const stretch = azimuthal ? 1 : 1 / Math.max(0.08, Math.cos((lat * Math.PI) / 180));
      const rx = Math.min(400, Math.max(2.5, 2.1 * perDegree));
      const ry = Math.min(400, Math.max(2.5, 2.1 * perDegree * stretch));
      if (p[0] < -rx || p[0] > width + rx || p[1] < -ry || p[1] > height + ry) continue;
      ctx.globalAlpha = Math.max(0.025, Math.min(0.25, chance / 320));
      ctx.drawImage(glow, p[0] - rx, p[1] - ry, 2 * rx, 2 * ry);
      if (chance >= AURORA_LIKELY && !moving) {
        anyLikely = true;
        likely.globalAlpha = 0.5;
        likely.drawImage(mask, p[0] - rx, p[1] - ry, 2 * rx, 2 * ry);
      }
    }
    ctx.globalAlpha = 1;
    if (anyLikely) {
      // Keep the stripes only where the mask is.
      likely.globalAlpha = 1;
      likely.globalCompositeOperation = "source-in";
      likely.fillStyle = curtains(likely, c.aurora);
      likely.fillRect(0, 0, width, height);
      likely.globalCompositeOperation = "source-over";
      ctx.save();
      ctx.setTransform(1, 0, 0, 1, 0, 0);
      ctx.globalAlpha = 0.7;
      ctx.drawImage(auroraLikely, 0, 0);
      ctx.restore();
    }
  }

  /** Bumped when a forecast or reading changes, so the background is drawn again. */
  let fieldsVersion = 0;
  $effect(() => {
    void [absorption, coverage, muf, ionosondes, checks];
    fieldsVersion++;
  });

  /** The most a field is drawn at (its strongest cells). */
  const FIELD_ALPHA = { coverage: 0.5, absorption: 0.55 } as const;
  /** The furthest north and south the Mercator map goes. */
  const MERCATOR_LAT = 85;

  /** A world grid as one colour, stronger for a higher value. On the Mercator map it is
   *  drawn as an image, the grid's values blended smoothly between cells; on the azimuthal
   *  map, cell by cell. */
  function drawField(
    ctx: CanvasRenderingContext2D,
    grid: Grid,
    colour: string,
    kind: "absorption" | "coverage",
    project: (p: LatLon) => [number, number] | null,
  ) {
    if (!azimuthal) {
      const image = fieldImage(grid, colour, kind);
      const west = project({ lat: 0, lon: grid.lon0 - grid.dlon / 2 });
      const top = project({ lat: MERCATOR_LAT, lon: 0 });
      const bottom = project({ lat: -MERCATOR_LAT, lon: 0 });
      if (!image || !west || !top || !bottom) return;
      const worldWidth = 2 * Math.PI * currentScale();
      ctx.save();
      ctx.imageSmoothingEnabled = true;
      ctx.imageSmoothingQuality = "high";
      // The image starts at the grid's west edge, wherever that falls; drawn either side too
      // so the world is covered across the edge.
      for (const k of [-1, 0, 1]) {
        ctx.drawImage(image, west[0] + k * worldWidth, top[1], worldWidth, bottom[1] - top[1]);
      }
      ctx.restore();
      return;
    }
    drawFieldCells(ctx, grid, colour, kind, project);
  }

  /** Field images, made once per grid and colour. */
  const fieldImages = new WeakMap<Grid, { key: string; canvas: HTMLCanvasElement }>();

  /** A field as an image in Mercator space: columns evenly in longitude from the grid's
   *  west edge round the world, rows evenly in Mercator y from 85° N to 85° S, each pixel
   *  blended from the four nearest cells. */
  function fieldImage(grid: Grid, colour: string, kind: "absorption" | "coverage"): HTMLCanvasElement | null {
    const key = `${colour}/${kind}`;
    const cached = fieldImages.get(grid);
    if (cached?.key === key) return cached.canvas;
    const W = grid.cols * 4;
    const H = 360;
    const canvas = document.createElement("canvas");
    canvas.width = W;
    canvas.height = H;
    const g = canvas.getContext("2d");
    if (!g) return null;
    g.fillStyle = colour;
    g.fillRect(0, 0, 1, 1);
    const [r, gr, b] = g.getImageData(0, 0, 1, 1).data;
    const img = g.createImageData(W, H);
    const yOf = (lat: number) => Math.log(Math.tan(Math.PI / 4 + (lat * Math.PI) / 360));
    const yTop = yOf(MERCATOR_LAT);
    const yBottom = yOf(-MERCATOR_LAT);
    const value = (row: number, col: number) => {
      const rr = Math.min(grid.rows - 1, Math.max(0, row));
      const cc = ((col % grid.cols) + grid.cols) % grid.cols;
      return grid.values[rr * grid.cols + cc] ?? 0;
    };
    for (let j = 0; j < H; j++) {
      const y = yTop + ((j + 0.5) / H) * (yBottom - yTop);
      const lat = (2 * Math.atan(Math.exp(y)) - Math.PI / 2) * (180 / Math.PI);
      const fr = (lat - grid.lat0) / grid.dlat;
      const r0 = Math.floor(fr);
      const tr = fr - r0;
      for (let i = 0; i < W; i++) {
        // Pixel i covers longitude from the grid's west edge; the cell centres are half a
        // cell in from it.
        const fc = ((i + 0.5) / W) * grid.cols - 0.5;
        const c0 = Math.floor(fc);
        const tc = fc - c0;
        const v =
          (value(r0, c0) * (1 - tc) + value(r0, c0 + 1) * tc) * (1 - tr) +
          (value(r0 + 1, c0) * (1 - tc) + value(r0 + 1, c0 + 1) * tc) * tr;
        const a = fieldStrength(kind, v) * FIELD_ALPHA[kind];
        const at = (j * W + i) * 4;
        img.data[at] = r ?? 0;
        img.data[at + 1] = gr ?? 0;
        img.data[at + 2] = b ?? 0;
        img.data[at + 3] = Math.round(a * 255);
      }
    }
    g.putImageData(img, 0, 0);
    fieldImages.set(grid, { key, canvas });
    return canvas;
  }

  /** A field cell by cell, for the azimuthal map. Cells are gathered into a few steps of
   *  strength and each step is filled at once, so neighbouring cells meet without seams. */
  function drawFieldCells(
    ctx: CanvasRenderingContext2D,
    grid: Grid,
    colour: string,
    kind: "absorption" | "coverage",
    project: (p: LatLon) => [number, number] | null,
  ) {
    const STEPS = 8;
    const MAX_ALPHA = FIELD_ALPHA[kind];
    const paths = Array.from({ length: STEPS }, () => new Path2D());
    const used = new Array<boolean>(STEPS).fill(false);
    const halfLat = grid.dlat / 2;
    const halfLon = grid.dlon / 2;
    // A cell wider than this on screen has been split by the edge of the world: skip it.
    const tooWide = Math.PI * currentScale();
    for (let r = 0; r < grid.rows; r++) {
      const lat = grid.lat0 + r * grid.dlat;
      const south = Math.max(-85, lat - halfLat);
      const north = Math.min(85, lat + halfLat);
      if (north <= south) continue;
      for (let col = 0; col < grid.cols; col++) {
        const value = grid.values[r * grid.cols + col] ?? 0;
        const strength = fieldStrength(kind, value);
        if (strength <= 0) continue;
        const lon = grid.lon0 + col * grid.dlon;
        const corners = [
          project({ lat: south, lon: lon - halfLon }),
          project({ lat: south, lon: lon + halfLon }),
          project({ lat: north, lon: lon + halfLon }),
          project({ lat: north, lon: lon - halfLon }),
        ];
        if (corners.some((p) => !p)) continue;
        const xs = corners.map((p) => p![0]);
        const ys = corners.map((p) => p![1]);
        if (Math.max(...xs) - Math.min(...xs) > tooWide) continue;
        if (Math.max(...xs) < 0 || Math.min(...xs) > width || Math.max(...ys) < 0 || Math.min(...ys) > height) continue;
        const step = Math.min(STEPS - 1, Math.floor(strength * STEPS));
        const path = paths[step]!;
        path.moveTo(xs[0]!, ys[0]!);
        for (let i = 1; i < 4; i++) path.lineTo(xs[i]!, ys[i]!);
        path.closePath();
        used[step] = true;
      }
    }
    ctx.fillStyle = colour;
    for (let i = 0; i < STEPS; i++) {
      if (!used[i]) continue;
      ctx.globalAlpha = (MAX_ALPHA * (i + 1)) / STEPS;
      ctx.fill(paths[i]!);
    }
    ctx.globalAlpha = 1;
  }

  /** The MUF(3000) contour lines, worked out once per map. */
  const mufLines = $derived(muf ? contours(muf, MUF_LEVELS.map((l) => l.mhz)) : []);

  /** The MUF map: a line at the bottom of each band, labelled with the band, every so often
   *  along it. Inside a line, that band reaches 3000 km in one hop. */
  function drawMuf(
    ctx: CanvasRenderingContext2D,
    c: Colours,
    shape: (o: GeoPermissibleObjects) => void,
    project: (p: LatLon) => [number, number] | null,
  ) {
    ctx.lineJoin = "round";
    const labelled: [number, number][] = [];
    ctx.font = `600 10.5px ${c.sans}`;
    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    for (const [i, line] of mufLines.entries()) {
      if (line.segments.length === 0) continue;
      const band = MUF_LEVELS[i]?.band ?? "";
      // Set for every line: drawing a label leaves the halo colour behind.
      ctx.strokeStyle = c.muf;
      ctx.globalAlpha = 0.85;
      ctx.lineWidth = band === "20m" || band === "10m" ? 1.6 : 1;
      shape({ type: "MultiLineString", coordinates: line.segments });
      ctx.stroke();
      ctx.globalAlpha = 1;
      // Labels at least 180 px from each other, a few per line.
      let placed = 0;
      for (let k = 0; k < line.segments.length && placed < 6; k += 7) {
        const [[x1, y1], [x2, y2]] = line.segments[k]!;
        const at = project({ lat: (y1 + y2) / 2, lon: (x1 + x2) / 2 });
        if (!at || at[0] < 20 || at[0] > width - 20 || at[1] < 12 || at[1] > height - 12) continue;
        if (labelled.some(([x, y]) => Math.hypot(x - at[0], y - at[1]) < 180)) continue;
        label(ctx, band, at[0], at[1], c.muf, c.halo);
        labelled.push(at);
        placed++;
      }
    }
  }

  /** Ionosondes: a ring with a dot, and the latest foF2 beside it. The map is given only
   *  those with a current reading. */
  function drawIonosondes(ctx: CanvasRenderingContext2D, c: Colours, project: (p: LatLon) => [number, number] | null) {
    ctx.font = `10.5px ${c.mono}`;
    ctx.textAlign = "left";
    ctx.textBaseline = "middle";
    for (const s of ionosondes) {
      const at = project({ lat: s.lat, lon: s.lon });
      if (!at || at[0] < -10 || at[0] > width + 10 || at[1] < -10 || at[1] > height + 10) continue;
      ctx.beginPath();
      ctx.arc(at[0], at[1], 5, 0, 2 * Math.PI);
      ctx.fillStyle = c.halo;
      ctx.fill();
      ctx.lineWidth = 1.5;
      ctx.strokeStyle = c.ionosonde;
      ctx.stroke();
      ctx.beginPath();
      ctx.arc(at[0], at[1], 1.6, 0, 2 * Math.PI);
      ctx.fillStyle = c.ionosonde;
      ctx.fill();
      if (s.fof2 != null) label(ctx, s.fof2.toFixed(1), at[0] + 8, at[1], c.ionosonde, c.halo);
    }
  }

  /** Live reports set against the forecast: a filled dot where the forecast had the band
   *  open, a hollow ring with a cross where it didn't. Shape as well as fill tells them
   *  apart. */
  function drawChecks(ctx: CanvasRenderingContext2D, c: Colours, project: (p: LatLon) => [number, number] | null) {
    drawnChecks = [];
    for (const check of checks) {
      const at = project({ lat: check.lat, lon: check.lon });
      if (!at || at[0] < -10 || at[0] > width + 10 || at[1] < -10 || at[1] > height + 10) continue;
      const [x, y] = at;
      drawnChecks.push({ check, x, y });
      ctx.beginPath();
      ctx.arc(x, y, 5.5, 0, 2 * Math.PI);
      ctx.fillStyle = c.halo;
      ctx.fill();
      ctx.beginPath();
      ctx.arc(x, y, 3.8, 0, 2 * Math.PI);
      if (check.agreed) {
        ctx.fillStyle = c.psk;
        ctx.fill();
      } else {
        ctx.lineWidth = 1.5;
        ctx.strokeStyle = c.psk;
        ctx.stroke();
        ctx.beginPath();
        ctx.moveTo(x - 2.2, y - 2.2);
        ctx.lineTo(x + 2.2, y + 2.2);
        ctx.moveTo(x + 2.2, y - 2.2);
        ctx.lineTo(x - 2.2, y + 2.2);
        ctx.stroke();
      }
    }
  }

  /** Where the striped part of the aurora is drawn before it is laid on the map. */
  let auroraLikely: HTMLCanvasElement | null = null;

  let curtainCache: { pattern: CanvasPattern; colour: string } | null = null;
  /** Upright stripes, two pixels on and two off. */
  function curtains(ctx: CanvasRenderingContext2D, colour: string): CanvasPattern | string {
    if (curtainCache?.colour === colour) return curtainCache.pattern;
    const tile = document.createElement("canvas");
    tile.width = 4;
    tile.height = 4;
    const t = tile.getContext("2d");
    if (!t) return colour;
    t.fillStyle = colour;
    t.fillRect(0, 0, 2, 4);
    const pattern = ctx.createPattern(tile, "repeat");
    if (!pattern) return colour;
    curtainCache = { pattern, colour };
    return pattern;
  }

  /** Bumped when a new aurora forecast arrives, so the background is drawn again. */
  let auroraVersion = 0;
  $effect(() => {
    void aurora;
    auroraVersion++;
  });

  type ProjectionAt = (
    offset: number,
    target?: CanvasRenderingContext2D,
  ) => {
    shape: (o: GeoPermissibleObjects) => void;
    project: (p: LatLon) => [number, number] | null;
  };

  /** The two cached layers of marks, and whether they need drawing again. */
  let marksBelow: HTMLCanvasElement | null = null;
  let marksAbove: HTMLCanvasElement | null = null;
  let marksDirty = true;

  function layerContext(existing: HTMLCanvasElement | null, dpr: number): [HTMLCanvasElement, CanvasRenderingContext2D] {
    const layer = existing ?? document.createElement("canvas");
    layer.width = canvas.width;
    layer.height = canvas.height;
    const g = layer.getContext("2d")!;
    g.setTransform(dpr, 0, 0, dpr, 0, 0);
    return [layer, g];
  }

  function renderMarks(c: Colours, offsets: number[], projectionAt: ProjectionAt, dpr: number) {
    let below: CanvasRenderingContext2D;
    let above: CanvasRenderingContext2D;
    [marksBelow, below] = layerContext(marksBelow, dpr);
    [marksAbove, above] = layerContext(marksAbove, dpr);
    drawn = [];
    const order = [...points].sort((p, q) => q.rank - p.rank);
    for (const offset of offsets) {
      // Great-circle paths from the station, under everything else
      if (home && layers.paths) {
        const ctx = below;
        const { shape } = projectionAt(offset, ctx);
        ctx.lineWidth = 1.2;
        for (const point of order) {
          if (point.source === "log") continue; // the log can hold thousands: marks only
          shape({ type: "LineString", coordinates: [[home.lon, home.lat], [point.lon, point.lat]] });
          ctx.strokeStyle = pointColour(point, c);
          ctx.globalAlpha = point.rank <= 1 ? 0.5 : 0.2;
          ctx.stroke();
        }
        ctx.globalAlpha = 1;
      }
      const ctx = above;
      const { project } = projectionAt(offset, ctx);
      const crowded = order.length > 60;
      const drawnHere: typeof drawn = [];
      for (const point of order) {
        const p = project(point);
        if (!p || p[0] < -20 || p[0] > width + 20 || p[1] < -20 || p[1] > height + 20) continue;
        const colour = pointColour(point, c);
        const r = radius(point, crowded);
        // Placed by country only: a dashed ring, like an area the station is somewhere in.
        if (point.approximate) {
          ctx.beginPath();
          ctx.arc(p[0], p[1], r + 5, 0, 2 * Math.PI);
          ctx.setLineDash([2, 2.5]);
          ctx.strokeStyle = c.halo;
          ctx.lineWidth = 3.5;
          ctx.stroke();
          ctx.strokeStyle = colour;
          ctx.lineWidth = 1.3;
          ctx.stroke();
          ctx.setLineDash([]);
        }
        // A solid ring of the halo colour, then the mark: filled, or hollow for an unconfirmed
        // log station.
        mark(ctx, point, p[0], p[1], r + 2);
        ctx.fillStyle = c.halo;
        ctx.fill();
        mark(ctx, point, p[0], p[1], point.tone === "logged" ? r - 0.9 : r);
        if (point.tone === "logged") {
          ctx.strokeStyle = colour;
          ctx.lineWidth = 1.8;
          ctx.stroke();
        } else {
          ctx.fillStyle = colour;
          ctx.fill();
        }
        drawnHere.push({ point, x: p[0], y: p[1] });
      }
      // Callsigns, most interesting first, skipping any that would overlap one already drawn
      ctx.textAlign = "left";
      ctx.textBaseline = "middle";
      // Boxes laid over the map (the Working label, the key, the readout) count as taken, so
      // no callsign is drawn underneath one.
      const taken: [number, number, number, number][] = overlayBoxes();
      const free = (x: number, y: number, w: number, h: number) =>
        x >= 0 &&
        y >= 0 &&
        x + w <= width &&
        y + h <= height &&
        !taken.some(([tx, ty, tw, th]) => x < tx + tw && tx < x + w && y < ty + th && ty < y + h);

      // Stations calling us, and the one being worked: rings and bold labels, before the other
      // labels so these always get theirs.
      const ring = (x: number, y: number, r: number, alpha = 1) => {
        ctx.globalAlpha = alpha;
        ctx.beginPath();
        ctx.arc(x, y, r, 0, 2 * Math.PI);
        ctx.strokeStyle = c.halo;
        ctx.lineWidth = 5;
        ctx.stroke();
        ctx.strokeStyle = c.accent;
        ctx.lineWidth = 2.5;
        ctx.stroke();
        ctx.globalAlpha = 1;
      };
      /** A bold label beside a ring: to the right if there is room, else to the left, below
       *  or above, so it never runs under a box over the map or off its edge. */
      const boldLabel = (text: string, cx: number, cy: number, gap: number) => {
        ctx.font = `700 12px ${c.mono}`;
        const w = ctx.measureText(text).width + 4;
        const spots: [number, number][] = [
          [cx + gap, cy],
          [cx - gap - w, cy],
          [cx - w / 2, cy + gap + 8],
          [cx - w / 2, cy - gap - 8],
        ];
        const [x, y] = spots.find(([x, y]) => free(x, y - 8, w, 16)) ?? spots[0]!;
        taken.push([x, y - 8, w, 16]);
        label(ctx, text, x, y, c.text, c.halo);
      };
      // The station's own mark and label are drawn last, on top, so keep their room free:
      // another callsign beside it would be half hidden under it.
      if (home) {
        const p = project(home);
        if (p) {
          taken.push([p[0] - 11, p[1] - 11, 22, 22]);
          if (homeLabel) {
            ctx.font = `700 12px ${c.mono}`;
            taken.push([p[0] + 12, p[1] - 8, ctx.measureText(homeLabel).width + 6, 16]);
          }
        }
      }
      for (const caller of calling) {
        const p = project(caller);
        if (!p) continue;
        ring(p[0], p[1], 10);
        // The pulse round it is drawn frame by frame (drawLive); with less motion, a still ring.
        if (reducedMotion) ring(p[0], p[1], 15);
        boldLabel(`${caller.call} calling`, p[0], p[1], reducedMotion ? 19 : 14);
      }
      if (working && !calling.some((k) => k.call === working.call)) {
        const p = project(working);
        if (p) {
          ring(p[0], p[1], 10);
          boldLabel(working.call, p[0], p[1], 14);
        }
      }
      drawn.push(...drawnHere);
      for (const { point, x, y } of [...drawnHere].reverse()) {
        if (crowded && point.rank > 1 && view.zoom < 2.5) continue;
        // Labels are text-coloured for legibility; the mark beside each one carries its meaning.
        // Needed stations are labelled in bold.
        ctx.font = `${point.rank <= 1 ? 700 : 500} 11px ${c.mono}`;
        const w = ctx.measureText(point.call).width + 4;
        const gap = radius(point, crowded) + (point.approximate ? 8 : 4);
        // To the right of the mark, or to the left if that's clear and the right isn't.
        const lx = [x + gap, x - gap - w].find((lx) => free(lx, y - 7, w, 14));
        if (lx === undefined) continue;
        taken.push([lx, y - 7, w, 14]);
        label(ctx, point.call, lx, y, c.text, c.halo);
      }

      // The station
      if (home) {
        const p = project(home);
        if (p) {
          ctx.beginPath();
          ctx.arc(p[0], p[1], 9, 0, 2 * Math.PI);
          ctx.strokeStyle = c.halo;
          ctx.lineWidth = 4;
          ctx.stroke();
          ctx.strokeStyle = c.accent;
          ctx.lineWidth = 2;
          ctx.stroke();
          ctx.beginPath();
          ctx.arc(p[0], p[1], 3.5, 0, 2 * Math.PI);
          ctx.fillStyle = c.accent;
          ctx.fill();
          if (homeLabel) {
            ctx.font = `700 12px ${c.mono}`;
            ctx.textAlign = "left";
            ctx.textBaseline = "middle";
            label(ctx, homeLabel, p[0] + 14, p[1], c.accent, c.halo);
          }
        }
      }
    }
  }

  /** What moves or follows the pointer, drawn every frame over the cached layers: `below`
   *  the marks, the bold path to the station being worked; `above` them, a caller's pulse and
   *  the path to the pointer with the mark under it picked out. */
  function drawLive(ctx: CanvasRenderingContext2D, c: Colours, offsets: number[], projectionAt: ProjectionAt, part: "below" | "above") {
    const animate = !reducedMotion;
    const phase = performance.now();
    for (const offset of offsets) {
      const { shape, project } = projectionAt(offset, ctx);
      if (part === "below") {
      // The station being worked in WSJT-X: a bold path on a halo, its dashes marching from here
      // to there (standing still for those who ask for less motion). Drawn whether or not the
      // Paths layer is on.
      if (home && working) {
        shape({ type: "LineString", coordinates: [[home.lon, home.lat], [working.lon, working.lat]] });
        ctx.lineCap = "round";
        ctx.strokeStyle = c.halo;
        ctx.lineWidth = 7;
        ctx.stroke();
        ctx.strokeStyle = c.accent;
        ctx.lineWidth = 3.5;
        if (animate) {
          ctx.setLineDash([12, 9]);
          ctx.lineDashOffset = -((phase / 45) % 21);
        }
        ctx.stroke();
        ctx.setLineDash([]);
        ctx.lineDashOffset = 0;
        ctx.lineCap = "butt";
      }
      if (home && beam !== null && Number.isFinite(beam)) drawBeam(ctx, c, shape, project, home, beam);

        continue;
      }
      if (animate) {
        for (const caller of calling) {
          const p = project(caller);
          if (!p) continue;
          const grow = (phase % 1500) / 1500;
          ctx.globalAlpha = 1 - grow;
          ctx.beginPath();
          ctx.arc(p[0], p[1], 10 + 12 * grow, 0, 2 * Math.PI);
          ctx.strokeStyle = c.halo;
          ctx.lineWidth = 5;
          ctx.stroke();
          ctx.strokeStyle = c.accent;
          ctx.lineWidth = 2.5;
          ctx.stroke();
          ctx.globalAlpha = 1;
        }
      }
      if (hoverPoint) {
        const p = project(hoverPoint);
        if (p) {
          mark(ctx, hoverPoint, p[0], p[1], 9);
          ctx.strokeStyle = c.text;
          ctx.lineWidth = 1.5;
          ctx.stroke();
        }
      }
      if (hoverCheck && !hoverPoint) {
        const p = project(hoverCheck);
        if (p) {
          ctx.beginPath();
          ctx.arc(p[0], p[1], 8, 0, 2 * Math.PI);
          ctx.strokeStyle = c.text;
          ctx.lineWidth = 1.5;
          ctx.stroke();
        }
      }
      // The path from the station to the point under the pointer, or to the pointer itself
      const target = hoverPoint ?? hoverCheck ?? hover;
      if (home && target && !drag) {
        shape({ type: "LineString", coordinates: [[home.lon, home.lat], [target.lon, target.lat]] });
        ctx.setLineDash([6, 4]);
        ctx.strokeStyle = c.accent;
        ctx.lineWidth = 1.5;
        ctx.stroke();
        ctx.setLineDash([]);
      }
    }
  }

  /** Where the beam points: on the azimuthal map a wedge as wide as the beam, out from the
   *  station to the edge; on the Mercator map the great circle along its heading. Labelled
   *  with the heading. */
  function drawBeam(
    ctx: CanvasRenderingContext2D,
    c: Colours,
    shape: (o: GeoPermissibleObjects) => void,
    project: (p: LatLon) => [number, number] | null,
    from: LatLon,
    heading: number,
  ) {
    const text = `Beam ${String(Math.round(((heading % 360) + 360) % 360)).padStart(3, "0")}°`;
    ctx.font = `700 12px ${c.sans}`;
    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    if (azimuthal) {
      const cx = azCx();
      const cy = azCy();
      const r = discRadius();
      const toAngle = (b: number) => ((b - 90) * Math.PI) / 180;
      ctx.beginPath();
      ctx.moveTo(cx, cy);
      ctx.arc(cx, cy, r, toAngle(heading - BEAM_WIDTH / 2), toAngle(heading + BEAM_WIDTH / 2));
      ctx.closePath();
      ctx.globalAlpha = 0.16;
      ctx.fillStyle = c.accent;
      ctx.fill();
      ctx.globalAlpha = 1;
      const [x, y] = atBearing(cx, cy, heading, r);
      ctx.beginPath();
      ctx.moveTo(cx, cy);
      ctx.lineTo(x, y);
      ctx.strokeStyle = c.halo;
      ctx.lineWidth = 5;
      ctx.stroke();
      ctx.strokeStyle = c.accent;
      ctx.lineWidth = 2.5;
      ctx.stroke();
      const [lx, ly] = atBearing(cx, cy, heading, Math.min(r * 0.62, 160));
      label(ctx, text, lx, ly, c.accent, c.halo);
      return;
    }
    // Every 500 km round to just short of the antipode, so the line follows the great
    // circle the whole way.
    const coordinates: [number, number][] = [];
    for (let km = 0; km <= 19_500; km += 500) {
      const p = destination(from, heading, km);
      coordinates.push([p.lon, p.lat]);
    }
    shape({ type: "LineString", coordinates });
    ctx.strokeStyle = c.halo;
    ctx.lineWidth = 5;
    ctx.stroke();
    ctx.strokeStyle = c.accent;
    ctx.lineWidth = 2.5;
    ctx.setLineDash([10, 6]);
    ctx.stroke();
    ctx.setLineDash([]);
    const p = project(destination(from, heading, 1500));
    if (p) label(ctx, text, p[0], p[1], c.accent, c.halo);
  }

  // ------------------------------------------------------------------------------------------
  // Propagation heat

  /** A soft round glow in one colour, drawn once per band and colour, then stamped. */
  const sprites = new Map<string, HTMLCanvasElement>();
  function sprite(colour: string): HTMLCanvasElement {
    let s = sprites.get(colour);
    if (s) return s;
    s = document.createElement("canvas");
    s.width = s.height = 64;
    const g = s.getContext("2d")!;
    // Full colour in the middle, fading smoothly (roughly as a bell curve) to nothing at the
    // edge, so neighbouring glows blend into one patch instead of a cluster of dots.
    const grad = g.createRadialGradient(32, 32, 0, 32, 32, 32);
    for (const [at, alpha] of [[0, 1], [0.2, 0.85], [0.45, 0.45], [0.7, 0.15], [1, 0]] as const) {
      g.globalAlpha = 1;
      grad.addColorStop(at, withAlpha(colour, alpha));
    }
    g.fillStyle = grad;
    g.fillRect(0, 0, 64, 64);
    sprites.set(colour, s);
    return s;
  }

  /** A colour (hex, or anything the canvas understands) at some opacity. */
  function withAlpha(colour: string, alpha: number): string {
    const m = /^#([0-9a-f]{6})$/i.exec(colour.trim());
    if (!m) return colour;
    const n = parseInt(m[1]!, 16);
    return `rgba(${n >> 16}, ${(n >> 8) & 255}, ${n & 255}, ${alpha})`;
  }

  /** How big a glow is on screen: a few hundred km, never too small to see or so big it
   *  swamps the map. */
  function glowRadius(scale: number): number {
    const degree = (scale * Math.PI) / 180; // pixels per degree at the equator
    return Math.max(20, Math.min(110, 6 * degree));
  }

  /** The heat layer, drawn once for each view and reused while only marks change. */
  let heatCanvas: HTMLCanvasElement | null = null;
  let heatKey = "";
  let heatSeen: Heat | null = null;
  /** Where each heat cell was drawn, for the readout. */
  let heatDrawn: { cell: HeatCell; x: number; y: number }[] = [];
  let heatR = 12;

  function heatLayer(
    c: Colours,
    offsets: number[],
    projectionAt: (offset: number, target?: CanvasRenderingContext2D) => {
      shape: (o: GeoPermissibleObjects) => void;
      project: (p: LatLon) => [number, number] | null;
    },
    dpr: number,
  ): HTMLCanvasElement | null {
    if (!heat) return null;
    const key = JSON.stringify([canvas.width, canvas.height, view, themeVersion, moving, azimuthal, azZoom]);
    if (heatCanvas && key === heatKey && heatSeen === heat) return heatCanvas;
    heatCanvas ??= document.createElement("canvas");
    heatCanvas.width = canvas.width;
    heatCanvas.height = canvas.height;
    const ctx = heatCanvas.getContext("2d");
    if (!ctx) return null;
    heatKey = key;
    heatSeen = heat;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    const scale = currentScale();
    const r = glowRadius(scale);
    heatR = r;
    heatDrawn = [];
    const colourOf = new Map<string, string>();
    const colour = (band: string) => {
      let v = colourOf.get(band);
      if (!v) colourOf.set(band, (v = c.band(band)));
      return v;
    };
    // Weakest first, so strong places sit on top.
    const cells = [...heat.cells].sort((a, b) => a.weight - b.weight);
    for (const offset of offsets) {
      const { shape, project } = projectionAt(offset, ctx);
      // Links: under the glow's bright middle, over its fringe.
      ctx.lineCap = "round";
      // While the map moves, only the freshest links are drawn, to keep it smooth. The more
      // there are, the fainter each is, so a busy band reads as a web, not a tangle.
      const thin = Math.min(1, Math.sqrt(80 / Math.max(1, heat.links.length)));
      for (const link of moving ? heat.links.slice(0, 200) : heat.links) {
        shape({ type: "LineString", coordinates: [[link.a.lon, link.a.lat], [link.b.lon, link.b.lat]] });
        ctx.globalAlpha = Math.min(0.9, (0.25 + 0.65 * link.weight) * (link.qso ? 1 : thin));
        if (link.qso) {
          ctx.strokeStyle = c.halo;
          ctx.lineWidth = 3.6;
          ctx.stroke();
        }
        ctx.strokeStyle = colour(link.band);
        ctx.lineWidth = link.qso ? 2 : 0.7 + 1.3 * link.weight;
        ctx.stroke();
      }
      for (const cell of cells) {
        const p = project(cell);
        if (!p || p[0] < -r || p[0] > width + r || p[1] < -r || p[1] > height + r) continue;
        ctx.globalAlpha = 0.14 + 0.5 * cell.weight;
        ctx.drawImage(sprite(colour(cell.band)), p[0] - r, p[1] - r, 2 * r, 2 * r);
        heatDrawn.push({ cell, x: p[0], y: p[1] });
      }
    }
    ctx.globalAlpha = 1;
    ctx.lineCap = "butt";
    return heatCanvas;
  }

  /** The heat cells whose glow covers a place on screen. */
  function heatUnder(x: number, y: number): HeatCell[] {
    if (!heat) return [];
    const limit = (heatR * 0.6) ** 2;
    return heatDrawn.filter((d) => (d.x - x) ** 2 + (d.y - y) ** 2 <= limit).map((d) => d.cell);
  }

  /** The Maidenhead grid: the levels chosen in `gridLines`, each once it is big enough to see,
   *  and, if chosen, the names of the finest chosen level there is room to write. */
  function drawGrid(
    ctx: CanvasRenderingContext2D,
    c: Colours,
    shape: (o: GeoPermissibleObjects) => void,
    project: (p: LatLon) => [number, number] | null,
    scale: number,
  ) {
    const pxPerDegree = (scale * Math.PI) / 180;
    const squareWidth = 2 * pxPerDegree;
    const fieldWidth = 20 * pxPerDegree;
    const subWidth = squareWidth / 12;

    // Squares (2° × 1°) once they are big enough to see
    if (gridLines.squares && squareWidth >= 14) {
      shape(geoGraticule().extent([[-180, -90], [180.001, 90.001]]).step([2, 1])());
      ctx.strokeStyle = c.grid;
      // Fainter under the fields' lines, so the fields still stand out
      ctx.globalAlpha = gridLines.fields ? 0.35 : 0.6;
      ctx.lineWidth = gridLines.fields ? 0.6 : 0.8;
      ctx.stroke();
      ctx.globalAlpha = 1;
    }
    // Subsquares (5′ × 2.5′), well zoomed in, over what is on screen only
    if (gridLines.subsquares && subWidth >= 16) {
      const [west, east, south, north] = visibleBounds();
      const w0 = Math.floor(west * 12) / 12;
      const s0 = Math.floor(south * 24) / 24;
      shape(geoGraticule().extent([[w0, Math.max(-90, s0)], [east + 0.1, Math.min(90, north + 0.05)]]).step([2 / 24, 1 / 24])());
      ctx.strokeStyle = c.grid;
      ctx.globalAlpha = gridLines.squares ? 0.22 : 0.4;
      ctx.lineWidth = 0.5;
      ctx.stroke();
      ctx.globalAlpha = 1;
    }
    // Fields (20° × 10°)
    if (gridLines.fields) {
      shape(geoGraticule().extent([[-180, -90], [180.001, 90.001]]).step([20, 10])());
      ctx.strokeStyle = c.grid;
      ctx.lineWidth = 1;
      ctx.stroke();
    }

    if (!gridLines.labels) return;
    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    const letter = (n: number) => String.fromCharCode(65 + n);
    // Names for the levels drawn; with no level chosen, for whichever there is room for.
    const noLines = !gridLines.fields && !gridLines.squares && !gridLines.subsquares;
    const named = (level: "fields" | "squares" | "subsquares") => noLines || gridLines[level];

    // Labels: subsquares, squares or fields, the finest there is room for
    if (named("subsquares") && subWidth >= 120) {
      ctx.font = `600 ${Math.min(12, 8 + subWidth / 30)}px ${c.mono}`;
      const [west, east, south, north] = visibleBounds();
      const step = 2 / 24;
      for (let lon = Math.floor(west / step) * step; lon < east; lon += step) {
        for (let lat = Math.floor(south * 24) / 24; lat < north; lat += 1 / 24) {
          const wrapped = ((((lon + 180) % 360) + 360) % 360) - 180;
          const p = project({ lat: lat + 1 / 48, lon: wrapped + step / 2 });
          if (p) label(ctx, latLonToLocator(lat + 1 / 48, wrapped + step / 2, 6), p[0], p[1], c.gridLabel, c.halo);
        }
      }
    } else if (named("squares") && squareWidth >= 44) {
      ctx.font = `600 ${Math.min(13, 9 + squareWidth / 40)}px ${c.mono}`;
      const [west, east, south, north] = visibleBounds();
      for (let lon = Math.floor(west / 2) * 2; lon < east; lon += 2) {
        for (let lat = Math.max(-90, Math.floor(south)); lat < Math.min(90, north); lat += 1) {
          const wrapped = ((((lon + 180) % 360) + 360) % 360) - 180;
          const fx = Math.floor((wrapped + 180) / 20);
          const fy = Math.floor((lat + 90) / 10);
          const sx = Math.floor(((wrapped + 180) % 20) / 2);
          const sy = Math.floor((lat + 90) % 10);
          const p = project({ lat: lat + 0.5, lon: wrapped + 1 });
          if (p) label(ctx, `${letter(fx)}${letter(fy)}${sx}${sy}`, p[0], p[1], c.gridLabel, c.halo);
        }
      }
    } else if (named("fields") && fieldWidth >= 34) {
      ctx.font = `700 ${Math.min(22, 10 + fieldWidth / 30)}px ${c.mono}`;
      for (let fx = 0; fx < 18; fx++) {
        for (let fy = 0; fy < 18; fy++) {
          const p = project({ lat: fy * 10 - 85, lon: fx * 20 - 170 });
          if (p && p[1] > -20 && p[1] < height + 20) {
            label(ctx, `${letter(fx)}${letter(fy)}`, p[0], p[1], c.gridLabel, c.halo);
          }
        }
      }
    }
  }

  // ------------------------------------------------------------------------------------------
  // Labels: zone boundaries and numbers, the named parallels, and country and entity names
  // with their prefixes. They are laid out together, largest and most important first, and a
  // name that would be written over another one (or under a box over the map) is left out
  // until zooming in makes room for it.

  function anyLabels(): boolean {
    return Object.values(labels).some(Boolean);
  }

  function drawLabels(
    ctx: CanvasRenderingContext2D,
    c: Colours,
    offsets: number[],
    projectionAt: ProjectionAt,
    scale: number,
  ) {
    /** Room already written in: x, y, width, height. */
    const taken: [number, number, number, number][] = overlayBoxes();
    const r = azimuthal ? discRadius() : 0;
    const free = (x: number, y: number, w: number, h: number) => {
      if (x < 0 || y < 0 || x + w > width || y + h > height) return false;
      // On the azimuthal map, inside the disc
      if (azimuthal && Math.hypot(x + w / 2 - azCx(), y + h / 2 - azCy()) + Math.hypot(w, h) / 2 > r) return false;
      return !taken.some(([tx, ty, tw, th]) => x < tx + tw && tx < x + w && y < ty + th && ty < y + h);
    };
    const onScreen = (p: [number, number] | null, margin = 0): p is [number, number] =>
      p !== null && p[0] >= -margin && p[0] <= width + margin && p[1] >= -margin && p[1] <= height + margin;
    // The station's mark and callsign are drawn over everything, so keep their room free.
    if (home) {
      for (const offset of offsets) {
        const p = projectionAt(offset, ctx).project(home);
        if (!p) continue;
        taken.push([p[0] - 12, p[1] - 12, 24, 24]);
        if (homeLabel) {
          ctx.font = `700 12px ${c.mono}`;
          taken.push([p[0] + 12, p[1] - 9, ctx.measureText(homeLabel).width + 8, 18]);
        }
      }
    }

    const pxPerDegree = (scale * Math.PI) / 180;

    /** Names a line once, just above it, at the first place with room among its points ranked
     *  by `rank` (lowest first). */
    const nameAlong = (
      line: Polyline,
      text: string,
      colour: string,
      rank: (x: number, y: number, lon: number, lat: number) => number,
    ) => {
      ctx.font = `italic 500 11px ${c.sans}`;
      ctx.textAlign = "left";
      ctx.textBaseline = "middle";
      const w = ctx.measureText(text).width + 4;
      const along: { x: number; y: number; r: number }[] = [];
      for (const offset of offsets) {
        const { project } = projectionAt(offset, ctx);
        for (const [lon, lat] of line) {
          const p = project({ lat, lon });
          if (onScreen(p)) along.push({ x: p[0], y: p[1], r: rank(p[0], p[1], lon, lat) });
        }
      }
      along.sort((a, b) => a.r - b.r);
      for (const { x, y } of along) {
        const box: [number, number, number, number] = [x + 4, y - 15, w, 13];
        if (!free(...box)) continue;
        taken.push(box);
        label(ctx, text, x + 6, y - 8.5, colour, c.halo);
        return;
      }
    };
    /** Rank for a line's name: at the left of the flat map; on the azimuthal map, nearest the
     *  line straight up and down through the station. */
    const leftOrMiddle = (x: number) => (azimuthal ? Math.abs(x - azCx()) : x);

    // The continents: large, faint letters under everything else, which doesn't make room for
    // them. Left out when zoomed far in, where a whole continent is off the screen.
    if (labels.continents && (azimuthal || view.zoom <= 5)) {
      const big = Math.round(Math.min(36, 20 + (azimuthal ? azZoom : view.zoom) * 3));
      ctx.textAlign = "center";
      ctx.textBaseline = "middle";
      ctx.fillStyle = c.text;
      for (const offset of offsets) {
        const { project } = projectionAt(offset, ctx);
        for (const continent of CONTINENTS) {
          const p = project(continent);
          if (!onScreen(p, 80)) continue;
          if (azimuthal && Math.hypot(p[0] - azCx(), p[1] - azCy()) > r - big) continue;
          ctx.globalAlpha = 0.28;
          ctx.font = `800 ${big}px ${c.sans}`;
          ctx.fillText(continent.code, p[0], p[1]);
          ctx.globalAlpha = 0.5;
          ctx.font = `700 10.5px ${c.sans}`;
          ctx.fillText(continent.name.toUpperCase(), p[0], p[1] + big * 0.62 + 4);
        }
      }
      ctx.globalAlpha = 1;
    }

    // Latitude and longitude figures round the edge of the flat map (the azimuthal map has
    // its bearing ring instead), at the graticule's spacing.
    if (labels.coordinates && !azimuthal) {
      const step = graticuleStep(pxPerDegree);
      ctx.font = `600 10.5px ${c.mono}`;
      ctx.textBaseline = "middle";
      const xAt = (lon: number) => width / 2 + (lon - view.centreLon) * pxPerDegree;
      const lonAtX = (x: number) => view.centreLon + (x - width / 2) / pxPerDegree;
      const { project } = projectionAt(0, ctx);
      const top = pointAt(view, width, height, width / 2, 0).lat;
      const bottom = pointAt(view, width, height, width / 2, height).lat;
      ctx.textAlign = "left";
      for (let lat = Math.ceil(bottom / step) * step; lat <= top; lat += step) {
        if (Math.abs(lat) > 85) continue;
        const p = project({ lat, lon: view.centreLon });
        if (!p) continue;
        const text = formatEdgeDegrees(lat, "lat");
        const w = ctx.measureText(text).width + 4;
        const box: [number, number, number, number] = [2, p[1] - 7, w, 14];
        if (!free(...box)) continue;
        taken.push(box);
        label(ctx, text, 4, p[1], c.place, c.halo);
      }
      ctx.textAlign = "center";
      for (let lon = Math.ceil(lonAtX(0) / step) * step; lon <= lonAtX(width); lon += step) {
        const x = xAt(lon);
        const text = formatEdgeDegrees(lon, "lon");
        const w = ctx.measureText(text).width + 4;
        const box: [number, number, number, number] = [x - w / 2, height - 16, w, 14];
        if (!free(...box)) continue;
        taken.push(box);
        label(ctx, text, x, height - 9, c.place, c.halo);
      }
    }

    // The station's antipode, on the flat map (on the azimuthal map it is the whole rim): a
    // dashed ring with a cross, in the station's colour.
    if (labels.antipode && home && !azimuthal) {
      const far = antipode(home);
      const text = homeLabel ? `Antipode of ${homeLabel}` : "Your antipode";
      for (const offset of offsets) {
        const p = projectionAt(offset, ctx).project(far);
        if (!onScreen(p)) continue;
        ctx.beginPath();
        ctx.arc(p[0], p[1], 7, 0, 2 * Math.PI);
        ctx.strokeStyle = c.halo;
        ctx.lineWidth = 4;
        ctx.stroke();
        ctx.setLineDash([3, 2.5]);
        ctx.strokeStyle = c.accent;
        ctx.lineWidth = 1.8;
        ctx.stroke();
        ctx.setLineDash([]);
        ctx.beginPath();
        ctx.moveTo(p[0] - 3.5, p[1] - 3.5);
        ctx.lineTo(p[0] + 3.5, p[1] + 3.5);
        ctx.moveTo(p[0] + 3.5, p[1] - 3.5);
        ctx.lineTo(p[0] - 3.5, p[1] + 3.5);
        ctx.lineWidth = 1.6;
        ctx.stroke();
        taken.push([p[0] - 10, p[1] - 10, 20, 20]);
        ctx.font = `700 11px ${c.sans}`;
        ctx.textBaseline = "middle";
        ctx.textAlign = "left";
        const w = ctx.measureText(text).width + 4;
        const spot = ([[p[0] + 12, p[1] - 7], [p[0] - 12 - w, p[1] - 7]] as [number, number][]).find(([x, y]) =>
          free(x, y, w, 14),
        );
        if (spot) {
          taken.push([spot[0], spot[1], w, 14]);
          label(ctx, text, spot[0] + 2, p[1], c.accent, c.halo);
        }
      }
    }

    // Zones: the boundaries (CQ dashed, ITU dotted, so they differ by more than colour), then
    // the numbers. A kind being shaded has its own already.
    const zoneKinds = (["cq", "itu"] as const).filter(
      (k) => (k === "cq" ? labels.cqZones : labels.ituZones) && shade?.kind !== k,
    );
    if (zoneSets && zoneKinds.length) {
      ctx.strokeStyle = c.zone;
      ctx.lineCap = "round";
      for (const kind of zoneKinds) {
        ctx.setLineDash(kind === "cq" ? [7, 4] : [0.5, 4]);
        ctx.lineWidth = kind === "cq" ? 1.2 : 1.8;
        ctx.globalAlpha = 0.85;
        for (const offset of offsets) {
          const { shape } = projectionAt(offset, ctx);
          shape(zoneSets[kind].outlines);
          ctx.stroke();
        }
      }
      ctx.setLineDash([]);
      ctx.lineCap = "butt";
      ctx.globalAlpha = 1;
      ctx.textAlign = "left";
      ctx.textBaseline = "middle";
      const size = Math.min(18, 10 + view.zoom * 1.5);
      ctx.font = `700 ${size}px ${c.mono}`;
      for (const kind of zoneKinds) {
        const word = kind === "cq" ? "CQ" : "ITU";
        for (const offset of offsets) {
          const { project } = projectionAt(offset, ctx);
          for (const [zone, at] of Object.entries(zoneSets.labels[kind])) {
            const p = project({ lat: at[0], lon: at[1] });
            if (!onScreen(p, 20)) continue;
            const text = `${word} ${zone}`;
            const w = ctx.measureText(text).width + 4;
            const box: [number, number, number, number] = [p[0] - w / 2, p[1] - size / 2 - 1, w, size + 2];
            if (!free(...box)) continue;
            taken.push(box);
            label(ctx, text, p[0] - w / 2 + 2, p[1], c.zone, c.halo);
          }
        }
      }
    }

    // IARU (ITU) regions: long dashes. At sea, the ITU's lines A, B and C, kept off the land;
    // on land, the borders between countries in different regions.
    if (labels.iaruRegions) {
      const style = () => {
        ctx.strokeStyle = c.iaru;
        ctx.lineWidth = 2;
        ctx.globalAlpha = 0.75;
        ctx.setLineDash([16, 6]);
      };
      for (const offset of offsets) {
        const { shape } = projectionAt(offset, ctx);
        ctx.save();
        if (iaruLand) {
          ctx.beginPath();
          ctx.rect(-10, -10, width + 20, height + 20);
          geoPath(makeProjection(offset), ctx)(iaruLand.land);
          ctx.clip("evenodd");
        }
        style();
        for (const line of ITU_SEA_LINES) {
          shape({ type: "LineString", coordinates: densify(line, 1) });
          ctx.stroke();
        }
        ctx.restore();
        if (iaruLand) {
          style();
          shape(iaruLand.borders);
          ctx.stroke();
        }
      }
      ctx.setLineDash([]);
      ctx.globalAlpha = 1;
      ctx.font = `700 13px ${c.sans}`;
      ctx.textAlign = "center";
      ctx.textBaseline = "middle";
      for (const offset of offsets) {
        const { project } = projectionAt(offset, ctx);
        for (const { region, lat, lon } of REGION_LABELS) {
          const p = project({ lat, lon });
          if (!onScreen(p, 40)) continue;
          const text = `IARU Region ${region}`;
          const w = ctx.measureText(text).width + 6;
          const box: [number, number, number, number] = [p[0] - w / 2, p[1] - 9, w, 18];
          if (!free(...box)) continue;
          taken.push(box);
          label(ctx, text, p[0], p[1], c.iaru, c.halo);
        }
      }
    }

    // The equator, the tropics and the polar circles: dash-dot lines, each named once just
    // above its line: at the left of the Mercator map, and on the azimuthal map where it crosses
    // the station's meridian (straight up or down from the station), so the names stack there.
    if (labels.parallels) {
      const parallels = namedParallels(now);
      ctx.strokeStyle = c.parallel;
      ctx.lineWidth = 1;
      ctx.globalAlpha = 0.8;
      ctx.setLineDash([10, 4, 2, 4]);
      for (const offset of offsets) {
        const { shape } = projectionAt(offset, ctx);
        for (const parallel of parallels) {
          const coordinates: [number, number][] = [];
          for (let lon = -180; lon <= 180; lon += 2) coordinates.push([lon, parallel.lat]);
          shape({ type: "LineString", coordinates });
          ctx.stroke();
        }
      }
      ctx.setLineDash([]);
      ctx.globalAlpha = 1;
      for (const parallel of parallels) {
        const line: Polyline = [];
        for (let lon = -180; lon < 180; lon += 1) line.push([lon, parallel.lat]);
        nameAlong(line, `${parallel.name} ${formatLatitudeDM(parallel.lat)}`, c.parallel, leftOrMiddle);
      }
    }

    // The magnetic dip equator: a solid line, the only one of the label lines that is
    // unbroken, named like the parallels.
    if (labels.magneticEquator) {
      const line = magneticEquatorLine();
      ctx.strokeStyle = c.magnetic;
      ctx.lineWidth = 1.6;
      ctx.globalAlpha = 0.85;
      for (const offset of offsets) {
        projectionAt(offset, ctx).shape({ type: "LineString", coordinates: line });
        ctx.stroke();
      }
      ctx.globalAlpha = 1;
      nameAlong(line, "Magnetic (dip) equator", c.magnetic, leftOrMiddle);
    }

    // The International Date Line: dashed, in the parallels' colour, named in the North
    // Pacific where there is open sea beside it.
    if (labels.dateLine) {
      const line = densify(DATE_LINE, 1);
      ctx.strokeStyle = c.parallel;
      ctx.lineWidth = 1.6;
      ctx.globalAlpha = 0.85;
      ctx.setLineDash([6, 3]);
      for (const offset of offsets) {
        projectionAt(offset, ctx).shape({ type: "LineString", coordinates: line });
        ctx.stroke();
      }
      ctx.setLineDash([]);
      ctx.globalAlpha = 1;
      nameAlong(line, "International Date Line", c.parallel, (_x, _y, _lon, lat) => Math.abs(lat - 25));
    }

    // Country and entity names, and prefixes. Where a country and an entity share a name, the
    // entity's label (with its prefix) stands for both.
    if (labels.states && shade?.kind !== "regions" && regionSet) {
      // The state and province borders, under the names
      ctx.strokeStyle = c.border;
      ctx.lineWidth = 0.8;
      for (const offset of offsets) {
        projectionAt(offset, ctx).shape(regionSet.outlines);
        ctx.stroke();
      }
    }
    drawNames(ctx, c, offsets, projectionAt, scale, free, taken, onScreen);
    if (labels.states && shade?.kind !== "regions") drawStateCodes(ctx, c, offsets, projectionAt, scale, free, taken, onScreen);
  }

  type Free = (x: number, y: number, w: number, h: number) => boolean;
  type OnScreen = (p: [number, number] | null, margin?: number) => p is [number, number];

  /** How big a place is on screen: the side of a square of its area, in pixels. Mercator
   *  stretches by 1/cos(latitude). */
  function sideOnScreen(place: PlaceLabel, scale: number): number {
    const stretch = azimuthal ? 1 : 1 / Math.max(0.1, Math.cos((place.lat * Math.PI) / 180));
    return place.area > 0 ? Math.sqrt(place.area) * scale * stretch : 0;
  }

  /** State and province codes, once each has room inside its borders. */
  function drawStateCodes(
    ctx: CanvasRenderingContext2D,
    c: Colours,
    offsets: number[],
    projectionAt: ProjectionAt,
    scale: number,
    free: Free,
    taken: [number, number, number, number][],
    onScreen: OnScreen,
  ) {
    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    for (const place of stateLabels) {
      const side = sideOnScreen(place, scale);
      const text = place.prefix ?? place.name;
      const size = 10 + Math.min(2.5, Math.max(0, Math.log2(Math.max(1, side) / 40)));
      ctx.font = `600 ${size}px ${c.mono}`;
      const w = ctx.measureText(text).width + 4;
      if (side < Math.max(10, w * 0.8)) continue;
      for (const offset of offsets) {
        const p = projectionAt(offset, ctx).project(place);
        if (!onScreen(p, w)) continue;
        const box: [number, number, number, number] = [p[0] - w / 2, p[1] - size / 2 - 1, w, size + 2];
        if (!free(...box)) continue;
        taken.push(box);
        label(ctx, text, p[0], p[1], c.place, c.halo);
      }
    }
  }

  /** Country and entity names, and prefixes. */
  function drawNames(
    ctx: CanvasRenderingContext2D,
    c: Colours,
    offsets: number[],
    projectionAt: ProjectionAt,
    scale: number,
    free: Free,
    taken: [number, number, number, number][],
    onScreen: OnScreen,
  ) {
    const names = labels.countries || labels.entities || labels.prefixes;
    if (!names) return;
    const entityNames = new Set(labels.entities ? entityLabels.map((e) => e.name.toLowerCase()) : []);
    type Item = { place: PlaceLabel; country: boolean };
    const items: Item[] = [];
    if (labels.countries) {
      for (const place of countryLabels) {
        if (!entityNames.has(place.name.toLowerCase())) items.push({ place, country: true });
      }
    }
    if (labels.entities || labels.prefixes) for (const place of entityLabels) items.push({ place, country: false });
    items.sort((a, b) => b.place.area - a.place.area);

    const pxPerDegree = (scale * Math.PI) / 180;
    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    for (const { place, country } of items) {
      const side = sideOnScreen(place, scale);
      // Small places (islands, reefs, those with no outline at all) are named once the map is
      // zoomed well in, wherever there is room round them. A prefix is short, so it is written
      // on its own for a place too small for its name.
      const zoomedIn = pxPerDegree >= 30;
      const size = 10.5 + Math.min(3, Math.max(0, Math.log2(Math.max(1, side) / 40)));
      type Line = { text: string; font: string; colour: string };
      const prefixLine: Line | null =
        !country && labels.prefixes && place.prefix
          ? { text: place.prefix, font: `700 ${size}px ${c.mono}`, colour: c.prefix }
          : null;
      const nameLine: Line | null =
        country || labels.entities
          ? { text: place.name, font: `${country ? 600 : 500} ${size}px ${c.sans}`, colour: c.place }
          : null;
      const choices: Line[][] = [];
      if (side >= 12 || zoomedIn) {
        const full = [prefixLine, nameLine].filter((l): l is Line => l !== null);
        if (full.length) choices.push(full);
      }
      if (prefixLine && nameLine && (side >= 3 || zoomedIn)) choices.push([prefixLine]);
      else if (prefixLine && !nameLine && side >= 3 && side < 12) choices.push([prefixLine]);

      const lineHeight = size + 3;
      for (const lines of choices) {
        let w = 0;
        for (const line of lines) {
          ctx.font = line.font;
          w = Math.max(w, ctx.measureText(line.text).width + 4);
        }
        const h = lines.length * lineHeight;
        // The words must fit, roughly, within the place (a little over is fine), unless it is
        // only a prefix or the map is zoomed well in.
        const onlyPrefix = lines.length === 1 && lines[0] === prefixLine;
        if (!zoomedIn && !onlyPrefix && side < Math.min(w * 0.6, 60)) continue;
        let placed = false;
        for (const offset of offsets) {
          const { project } = projectionAt(offset, ctx);
          const p = project(place);
          if (!onScreen(p, w)) continue;
          const box: [number, number, number, number] = [p[0] - w / 2, p[1] - h / 2, w, h];
          if (!free(...box)) continue;
          taken.push(box);
          placed = true;
          lines.forEach((line, i) => {
            ctx.font = line.font;
            label(ctx, line.text, p[0], p[1] - h / 2 + lineHeight * (i + 0.5), line.colour, c.halo);
          });
        }
        if (placed) break;
      }
    }
  }

  // ------------------------------------------------------------------------------------------
  // Shading: what the log has worked and confirmed. Confirmed areas are filled solid; worked
  // but unconfirmed ones are hatched, so the two differ in pattern as well as colour.

  let hatch: { pattern: CanvasPattern; colour: string } | null = null;
  function workedFill(ctx: CanvasRenderingContext2D, colour: string): CanvasPattern | string {
    if (hatch?.colour === colour) return hatch.pattern;
    const tile = document.createElement("canvas");
    tile.width = tile.height = 8;
    const t = tile.getContext("2d");
    if (!t) return colour;
    t.globalAlpha = 0.28;
    t.fillStyle = colour;
    t.fillRect(0, 0, 8, 8);
    t.globalAlpha = 0.95;
    t.strokeStyle = colour;
    t.lineWidth = 1.6;
    t.beginPath();
    for (const k of [-8, 0, 8]) {
      t.moveTo(k, 8);
      t.lineTo(k + 8, 0);
    }
    t.stroke();
    const pattern = ctx.createPattern(tile, "repeat");
    if (!pattern) return colour;
    hatch = { pattern, colour };
    return pattern;
  }

  function stateOf(key: string): "confirmed" | "worked" | null {
    if (!shade) return null;
    if (shade.confirmed.has(key)) return "confirmed";
    return shade.worked.has(key) ? "worked" : null;
  }

  /** The area set being shaded, at the detail the view wants. */
  function shadeAreas(): AreaSet | null {
    switch (shade?.kind) {
      case "dxcc":
        return (moving || view.zoom < 2.2 ? entitiesCoarse : entitiesDetail) ?? entitiesCoarse ?? entitiesDetail;
      case "cq":
        return zoneSets?.cq ?? null;
      case "itu":
        return zoneSets?.itu ?? null;
      case "regions":
        return regionSet;
      default:
        return null;
    }
  }

  const centres = new WeakMap<Area, [number, number]>();
  function centreOf(area: Area): [number, number] {
    let c = centres.get(area);
    if (!c) {
      c = geoCentroid(area.shape) as [number, number];
      centres.set(area, c);
    }
    return c;
  }

  function drawShade(
    ctx: CanvasRenderingContext2D,
    c: Colours,
    shape: (o: GeoPermissibleObjects) => void,
    project: (p: LatLon) => [number, number] | null,
    scale: number,
  ) {
    if (!shade) return;
    const [west, east, south, north] = visibleBounds();
    const fillFor = (st: "confirmed" | "worked") =>
      st === "confirmed" ? c.shadeConfirmed : workedFill(ctx, c.shadeWorked);
    // Zones cover the sea as well as the land, so they are shaded more lightly.
    const zones = shade.kind === "cq" || shade.kind === "itu";
    const alphaFor = (st: "confirmed" | "worked") => (st === "confirmed" ? (zones ? 0.32 : 0.5) : zones ? 0.7 : 1);

    const set = shadeAreas();
    if (set) {
      for (const area of set.areas) {
        const st = stateOf(area.key);
        if (!st || !boundsMeet(area.bounds, west, south, east, north)) continue;
        shape(area.shape);
        ctx.globalAlpha = alphaFor(st);
        ctx.fillStyle = fillFor(st);
        ctx.fill();
      }
      ctx.globalAlpha = 1;
      shape(set.outlines);
      ctx.strokeStyle = c.shadeLine;
      ctx.lineWidth = shade.kind === "dxcc" ? 0.7 : 1;
      ctx.stroke();
    }

    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    if ((shade.kind === "cq" || shade.kind === "itu") && zoneSets) {
      // Zone numbers, larger as the map zooms in
      const labels = zoneSets.labels[shade.kind];
      ctx.font = `700 ${Math.min(22, 11 + view.zoom * 2)}px ${c.mono}`;
      for (const [zone, at] of Object.entries(labels)) {
        const p = project({ lat: at[0], lon: at[1] });
        if (p && p[0] > -20 && p[0] < width + 20 && p[1] > -20 && p[1] < height + 20) {
          label(ctx, zone, p[0], p[1], c.text, c.halo);
        }
      }
    } else if (shade.kind === "regions" && regionSet && view.zoom >= 2.5) {
      // State and province codes, once there is room
      ctx.font = `600 ${Math.min(13, 8 + view.zoom)}px ${c.mono}`;
      for (const area of regionSet.areas) {
        if (!boundsMeet(area.bounds, west, south, east, north)) continue;
        const [lon, lat] = centreOf(area);
        const p = project({ lat, lon });
        if (p) label(ctx, area.key.split("-")[1] ?? area.key, p[0], p[1], c.text, c.halo);
      }
    } else if (shade.kind === "dxcc") {
      // Entities too small for the map's scale, as dots
      for (const dot of entityDots) {
        const p = project(dot);
        if (!p || p[0] < -10 || p[0] > width + 10 || p[1] < -10 || p[1] > height + 10) continue;
        const st = stateOf(dot.key);
        ctx.beginPath();
        ctx.arc(p[0], p[1], 4, 0, 2 * Math.PI);
        ctx.fillStyle = c.halo;
        ctx.fill();
        ctx.lineWidth = 1.5;
        ctx.strokeStyle = st ? (st === "confirmed" ? c.shadeConfirmed : c.shadeWorked) : c.shadeLine;
        if (st) {
          ctx.fillStyle = st === "confirmed" ? c.shadeConfirmed : c.shadeWorked;
          ctx.beginPath();
          ctx.arc(p[0], p[1], st === "confirmed" ? 3.2 : 2, 0, 2 * Math.PI);
          ctx.fill();
        }
        ctx.beginPath();
        ctx.arc(p[0], p[1], 3.5, 0, 2 * Math.PI);
        ctx.stroke();
      }
    } else if (shade.kind === "squares") {
      drawWorkedSquares(ctx, c, shape, project, scale, fillFor, alphaFor);
    } else if (shade.kind === "islands") {
      ctx.font = `600 11px ${c.mono}`;
      ctx.textAlign = "left";
      for (const island of shade.islands ?? []) {
        const p = project(island);
        if (!p || p[0] < -40 || p[0] > width + 40 || p[1] < -10 || p[1] > height + 10) continue;
        const colour = island.confirmed ? c.shadeConfirmed : c.shadeWorked;
        ctx.beginPath();
        ctx.arc(p[0], p[1], 5.5, 0, 2 * Math.PI);
        ctx.fillStyle = c.halo;
        ctx.fill();
        ctx.beginPath();
        ctx.arc(p[0], p[1], 4, 0, 2 * Math.PI);
        if (island.confirmed) {
          ctx.fillStyle = colour;
          ctx.fill();
        } else {
          ctx.strokeStyle = colour;
          ctx.lineWidth = 2;
          ctx.stroke();
        }
        if (view.zoom >= 1.8) label(ctx, island.reference, p[0] + 8, p[1], c.text, c.halo);
      }
    }
    ctx.globalAlpha = 1;
  }

  /** Squares (and, zoomed in, subsquares) worked, as Maidenhead rectangles. */
  function drawWorkedSquares(
    ctx: CanvasRenderingContext2D,
    c: Colours,
    shapeOf: (o: GeoPermissibleObjects) => void,
    project: (p: LatLon) => [number, number] | null,
    scale: number,
    fillFor: (st: "confirmed" | "worked") => string | CanvasPattern,
    alphaFor: (st: "confirmed" | "worked") => number,
  ) {
    if (!shade) return;
    const pxPerDegree = (scale * Math.PI) / 180;
    const subsquares = pxPerDegree * (2 / 24) >= 4 && shade.subWorked;
    // With the subsquares showing, the squares around them are fainter, so the subsquares
    // stand out within them.
    const squareAlpha = subsquares ? 0.35 : 1;
    const rect = (key: string, st: "confirmed" | "worked", fade = 1) => {
      const box = locatorBounds(key);
      if (!box) return;
      if (azimuthal) {
        // Squares aren't rectangles on this map: drawn as the shapes they are.
        const [w, s, e, n] = [box.west, box.south, box.west + box.width, box.south + box.height];
        shapeOf({ type: "Polygon", coordinates: [[[w, s], [w, n], [e, n], [e, s], [w, s]]] });
        ctx.globalAlpha = alphaFor(st) * fade;
        ctx.fillStyle = fillFor(st);
        ctx.fill();
        return;
      }
      const a = project({ lat: box.south + box.height, lon: box.west });
      const b = project({ lat: box.south, lon: box.west + box.width });
      if (!a || !b) return;
      const w = b[0] - a[0];
      const h = b[1] - a[1];
      // The far side of the world, where the projection wraps
      if (w <= 0 || a[0] > width || b[0] < 0 || a[1] > height || b[1] < 0) return;
      ctx.globalAlpha = alphaFor(st) * fade;
      ctx.fillStyle = fillFor(st);
      ctx.fillRect(a[0], a[1], w, h);
    };
    for (const key of shade.worked) rect(key, stateOf(key) ?? "worked", squareAlpha);
    if (subsquares) {
      const subState = (k: string) => (shade?.subConfirmed?.has(k) ? "confirmed" : "worked");
      for (const key of shade.subWorked ?? []) rect(key, subState(key));
    }
    ctx.globalAlpha = 1;
  }

  // What is under the pointer, for the readout
  $effect(() => {
    void [shade, entitiesCoarse, entitiesDetail, zoneSets, regionSet];
    const at = hover;
    if (!shade || !at) {
      hoverArea = null;
      return;
    }
    const word = (st: "confirmed" | "worked" | null) =>
      st === "confirmed" ? "confirmed" : st === "worked" ? "worked, not confirmed" : "not worked";
    if (shade.kind === "squares") {
      const sq = latLonToLocator(at.lat, at.lon, 4);
      const scale = currentScale();
      const sub = (scale * Math.PI) / 180 / 12 >= 4;
      const six = latLonToLocator(at.lat, at.lon, 6);
      const subState = shade.subConfirmed?.has(six) ? "confirmed" : shade.subWorked?.has(six) ? "worked" : null;
      hoverArea = sub ? `${sq} ${word(stateOf(sq))} · ${six} ${word(subState)}` : `${sq}: ${word(stateOf(sq))}`;
      return;
    }
    const set = shade.kind === "dxcc" ? (entitiesDetail ?? entitiesCoarse) : shadeAreas();
    if (!set) {
      hoverArea = null;
      return;
    }
    const point: [number, number] = [at.lon, at.lat];
    const area = set.areas.find(
      (a) => boundsMeet(a.bounds, at.lon - 0.01, at.lat - 0.01, at.lon + 0.01, at.lat + 0.01) && geoContains(a.shape, point),
    );
    hoverArea = area ? `${area.name}: ${word(stateOf(area.key))}` : null;
  });

  /** West, east (unwrapped, so east > west), south and north edges of what's on screen. */
  function visibleBounds(): [number, number, number, number] {
    if (azimuthal && home) {
      // Everything within the distance to the edge of the disc, as a box of latitude and
      // longitude round the station (the whole world when that reaches a pole).
      const reach = discRadius() / currentScale(); // radians from the station
      const d = (reach * 180) / Math.PI;
      const south = home.lat - d;
      const north = home.lat + d;
      if (d >= 90 || south <= -90 || north >= 90) {
        return [home.lon - 180, home.lon + 180, Math.max(-90, south), Math.min(90, north)];
      }
      const lat = (home.lat * Math.PI) / 180;
      const span = (Math.asin(Math.min(1, Math.sin(reach) / Math.cos(lat))) * 180) / Math.PI;
      return [home.lon - span, home.lon + span, south, north];
    }
    const scale = viewScale(view, width, height);
    const halfWidthDeg = ((width / 2 / scale) * 180) / Math.PI;
    const north = pointAt(view, width, height, 0, 0).lat;
    const south = pointAt(view, width, height, 0, height).lat;
    return [view.centreLon - halfWidthDeg, view.centreLon + halfWidthDeg, south, north];
  }

  // ------------------------------------------------------------------------------------------
  // Interaction

  function local(e: MouseEvent): [number, number] {
    const r = canvas.getBoundingClientRect();
    return [e.clientX - r.left, e.clientY - r.top];
  }

  function onpointerdown(e: PointerEvent) {
    if (e.button !== 0) return;
    box.setPointerCapture(e.pointerId);
    pressedAt = { x: e.clientX, y: e.clientY };
    // The azimuthal map stays centred on the station: a press there is only ever a click.
    if (azimuthal) return;
    drag = { x: e.clientX, y: e.clientY, id: e.pointerId };
    settleSoon();
  }

  function onpointermove(e: PointerEvent) {
    if (drag && e.pointerId === drag.id) {
      view = panView(view, width, height, e.clientX - drag.x, e.clientY - drag.y);
      drag = { ...drag, x: e.clientX, y: e.clientY };
      settleSoon();
    }
    const [x, y] = local(e);
    hover = placeAt(x, y);
    hoverPoint = drag ? null : nearest(x, y);
    hoverCheck = drag || hoverPoint ? null : nearestCheck(x, y);
    const under = drag ? [] : heatUnder(x, y);
    if (under.length || hoverHeat.length) hoverHeat = under;
  }

  /** The live report drawn nearest the pixel, within reach of the pointer. */
  function nearestCheck(x: number, y: number): ReportCheck | null {
    let best: ReportCheck | null = null;
    let bestDistance = 8 * 8;
    for (const d of drawnChecks) {
      const distance = (d.x - x) ** 2 + (d.y - y) ** 2;
      if (distance <= bestDistance) {
        best = d.check;
        bestDistance = distance;
      }
    }
    return best;
  }

  /** The point drawn nearest the pixel, within reach of the pointer. */
  function nearest(x: number, y: number): MapPoint | null {
    let best: MapPoint | null = null;
    let bestDistance = 10 * 10;
    for (const d of drawn) {
      const distance = (d.x - x) ** 2 + (d.y - y) ** 2;
      if (distance <= bestDistance) {
        best = d.point;
        bestDistance = distance;
      }
    }
    return best;
  }

  function onpointerup(e: PointerEvent) {
    if (azimuthal) {
      if (!pressedAt) return;
    } else {
      if (drag?.id !== e.pointerId) return;
      drag = null;
      settleSoon();
    }
    // A press and release without moving is a click on whatever is under the pointer.
    const moved = pressedAt ? Math.hypot(e.clientX - pressedAt.x, e.clientY - pressedAt.y) : Infinity;
    pressedAt = null;
    if (moved < 4) {
      const [x, y] = local(e);
      const point = nearest(x, y);
      if (point && clickable(point)) onpointclick?.(point);
    }
  }

  /** A right-click on a point opens its menu; on an empty place, the place's; off the map,
   *  the usual one. */
  function oncontextmenu(e: MouseEvent) {
    const [x, y] = local(e);
    const point = nearest(x, y);
    if (point && onpointmenu) {
      onpointmenu(point, e);
      return;
    }
    const check = nearestCheck(x, y);
    if (check && oncheckmenu) {
      oncheckmenu(check, e);
      return;
    }
    const place = placeAt(x, y);
    if (place && onplacemenu) onplacemenu(place, e);
  }

  function onwheel(e: WheelEvent) {
    e.preventDefault();
    // Mouse wheels send lines or large pixel steps; trackpads send many small ones.
    const delta = e.deltaMode === 1 ? e.deltaY * 33 : e.deltaY;
    const [x, y] = local(e);
    zoomBy(Math.exp(-delta * 0.0018), x, y);
  }

  function ondblclick(e: MouseEvent) {
    const [x, y] = local(e);
    zoomBy(e.shiftKey ? 0.5 : 2, x, y);
  }

  /** Zooms about a pixel on the Mercator map, or about the station on the azimuthal one. */
  function zoomBy(factor: number, x = width / 2, y = height / 2) {
    if (azimuthal) azZoom = clampAzZoom(azZoom * factor);
    else view = zoomViewAt(view, width, height, factor, x, y);
    settleSoon();
  }

  function onkeydown(e: KeyboardEvent) {
    const step = e.shiftKey ? 160 : 40;
    const moves: Record<string, [number, number]> = {
      ArrowLeft: [step, 0],
      ArrowRight: [-step, 0],
      ArrowUp: [0, step],
      ArrowDown: [0, -step],
    };
    const move = moves[e.key];
    if (move && !azimuthal) {
      view = panView(view, width, height, move[0], move[1]);
    } else if (e.key === "+" || e.key === "=") {
      zoomBy(1.5);
    } else if (e.key === "-" || e.key === "_") {
      zoomBy(1 / 1.5);
    } else if (e.key === "Home") {
      onrecentre?.();
    } else {
      return;
    }
    e.preventDefault();
    settleSoon();
  }
</script>

<!-- A role="application" region is interactive by ARIA's definition, but Svelte's checks
     don't count it as such; the map handles its own pointer and keyboard input. -->
<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
<div
  class="world-map"
  class:dragging={drag !== null}
  class:azimuthal
  class:pointing
  bind:this={box}
  tabindex="0"
  role="application"
  aria-label={azimuthal
    ? "Azimuthal map centred on your station. Scroll or plus and minus to zoom, Home for the whole world."
    : "World map. Drag or use the arrow keys to move it, scroll or plus and minus to zoom, Home to re-centre."}
  {onpointerdown}
  {onpointermove}
  {onpointerup}
  onpointercancel={onpointerup}
  onpointerleave={() => {
    hover = null;
    hoverPoint = null;
    hoverCheck = null;
    hoverHeat = [];
  }}
  {onwheel}
  {ondblclick}
  {oncontextmenu}
  {onkeydown}
>
  <canvas bind:this={canvas} aria-hidden="true"></canvas>
  {#if !coarse && !detailed}
    <div class="map-loading">Loading map…</div>
  {/if}
</div>
