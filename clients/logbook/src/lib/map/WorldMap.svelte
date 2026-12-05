<!--
  A world map in the Mercator projection, drawn on a canvas.

  Drag to move it (sideways turns the globe, so any longitude can be in the middle), scroll or
  pinch to zoom about the pointer, double-click to zoom in (Shift+double-click to zoom out).
  With the map focused, the arrow keys move it, + and - zoom, and Home asks the parent to
  re-centre it.

  Layers, drawn bottom to top: sea, graticule, land and borders, night and twilight with the
  greyline, Maidenhead grid, distance rings, propagation heat and links, paths and points,
  the path to the pointer, and the station.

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
  import { geoCentroid, geoCircle, geoContains, geoGraticule, geoMercator, geoPath, type GeoPermissibleObjects } from "d3-geo";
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
  } from "@shacksuite/ui";
  import { loadCoarseWorld, loadDetailedWorld, type WorldShapes } from "./worldData";
  import type { MapLayers, ShadeKind } from "./prefs.svelte";
  import {
    boundsMeet,
    loadEntities,
    loadEntityDots,
    loadFineWorld,
    loadRegions,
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
    home = null,
    homeLabel = "",
    points = [],
    now = new Date(),
    hover = $bindable(null),
    hoverPoint = $bindable(null),
    onrecentre,
    clickable = () => false,
    onpointclick,
    working = null,
    calling = [],
    overlayVersion = 0,
    shade = null,
    hoverArea = $bindable(null),
    heat = null,
    hoverHeat = $bindable([]),
  }: Props = $props();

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
    if (width === 0 || height === 0) return;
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
    marksDirty = true;
    cancelAnimationFrame(frame);
    frame = requestAnimationFrame(draw);
    return () => cancelAnimationFrame(frame);
  });
  $effect(() => {
    void [hover, hoverPoint, drag];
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
      ring: v("--map-ring"),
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

    const scale = viewScale(view, width, height);
    // Zoomed out on a wide screen the whole world is narrower than the box, so it is drawn
    // again either side, as many times as it takes to fill the width.
    const worldWidth = 2 * Math.PI * scale;
    const copies = worldWidth >= width - 1 ? 0 : Math.ceil((width / 2 - worldWidth / 2) / worldWidth);
    const offsets: number[] = [];
    for (let k = -copies; k <= copies; k++) offsets.push(k * worldWidth);

    const projectionAt = (offset: number, target: CanvasRenderingContext2D = ctx) => {
      const projection = geoMercator()
        .rotate([-view.centreLon, 0])
        .scale(scale)
        .translate([width / 2 + offset, height / 2 + view.centreY * scale])
        .precision(0.4);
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
        // Sea
        const sea = ctx.createLinearGradient(0, 0, 0, height);
        sea.addColorStop(0, c.seaTop);
        sea.addColorStop(1, c.seaBottom);
        ctx.fillStyle = sea;
        ctx.fillRect(0, 0, width, height);
        for (const offset of offsets) {
          const { shape, project } = projectionAt(offset, backdrop);
          // Graticule, when the grid isn't standing in for it
          if (!layers.grid) {
            shape(geoGraticule().step([15, 15])());
            ctx.strokeStyle = c.graticule;
            ctx.lineWidth = 1;
            ctx.stroke();
          }

          // Land: the detailed coastline and DXCC borders when zoomed in, else Natural Earth's
          // 1:50m countries (1:110m while moving).
          const ground = useFine && fine ? fine : world;
          if (useFine && fine && moving) {
            // West, south, east and north edges of the view, in degrees.
            const span = (width / 2 / scale) * (180 / Math.PI);
            const { invert } = projectionAt(offset, backdrop);
            const top = invert([0, 0]);
            const bottom = invert([0, height]);
            const s = bottom?.[1] ?? -90;
            const n = top?.[1] ?? 90;
            const w = view.centreLon - span - offset / scale * (180 / Math.PI);
            const e = w + 2 * span;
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

          // Maidenhead grid
          if (layers.grid || shade?.kind === "squares") drawGrid(ctx, c, shape, project, scale);

          // Distance rings around the station
          if (layers.rings && home) {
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
      }
    }
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.drawImage(base, 0, 0);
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
  }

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
      // The path from the station to the point under the pointer, or to the pointer itself
      const target = hoverPoint ?? hover;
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
    const key = JSON.stringify([canvas.width, canvas.height, view, themeVersion, moving]);
    if (heatCanvas && key === heatKey && heatSeen === heat) return heatCanvas;
    heatCanvas ??= document.createElement("canvas");
    heatCanvas.width = canvas.width;
    heatCanvas.height = canvas.height;
    const ctx = heatCanvas.getContext("2d");
    if (!ctx) return null;
    heatKey = key;
    heatSeen = heat;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    const scale = viewScale(view, width, height);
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

    // Squares (2° × 1°) once they are big enough to see
    if (squareWidth >= 14) {
      shape(geoGraticule().extent([[-180, -90], [180.001, 90.001]]).step([2, 1])());
      ctx.strokeStyle = c.grid;
      ctx.globalAlpha = 0.35;
      ctx.lineWidth = 0.6;
      ctx.stroke();
      ctx.globalAlpha = 1;
    }
    // Subsquares (5′ × 2.5′), well zoomed in, over what is on screen only
    const subWidth = squareWidth / 12;
    if (subWidth >= 16) {
      const [west, east, south, north] = visibleBounds();
      const w0 = Math.floor(west * 12) / 12;
      const s0 = Math.floor(south * 24) / 24;
      shape(geoGraticule().extent([[w0, Math.max(-90, s0)], [east + 0.1, Math.min(90, north + 0.05)]]).step([2 / 24, 1 / 24])());
      ctx.strokeStyle = c.grid;
      ctx.globalAlpha = 0.22;
      ctx.lineWidth = 0.5;
      ctx.stroke();
      ctx.globalAlpha = 1;
    }
    // Fields (20° × 10°)
    shape(geoGraticule().extent([[-180, -90], [180.001, 90.001]]).step([20, 10])());
    ctx.strokeStyle = c.grid;
    ctx.lineWidth = 1;
    ctx.stroke();

    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    const letter = (n: number) => String.fromCharCode(65 + n);

    // Labels: subsquares, squares or fields, whichever there is room for
    if (subWidth >= 120) {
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
    } else if (squareWidth >= 44) {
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
    } else if (fieldWidth >= 34) {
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
      drawWorkedSquares(ctx, c, project, scale, fillFor, alphaFor);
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
      const scale = viewScale(view, width, height);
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
    drag = { x: e.clientX, y: e.clientY, id: e.pointerId };
    pressedAt = { x: e.clientX, y: e.clientY };
    settleSoon();
  }

  function onpointermove(e: PointerEvent) {
    if (drag && e.pointerId === drag.id) {
      view = panView(view, width, height, e.clientX - drag.x, e.clientY - drag.y);
      drag = { ...drag, x: e.clientX, y: e.clientY };
      settleSoon();
    }
    const [x, y] = local(e);
    hover = pointAt(view, width, height, x, y);
    hoverPoint = drag ? null : nearest(x, y);
    const under = drag ? [] : heatUnder(x, y);
    if (under.length || hoverHeat.length) hoverHeat = under;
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
    if (drag?.id !== e.pointerId) return;
    drag = null;
    settleSoon();
    // A press and release without moving is a click on whatever is under the pointer.
    const moved = pressedAt ? Math.hypot(e.clientX - pressedAt.x, e.clientY - pressedAt.y) : Infinity;
    pressedAt = null;
    if (moved < 4) {
      const [x, y] = local(e);
      const point = nearest(x, y);
      if (point && clickable(point)) onpointclick?.(point);
    }
  }

  function onwheel(e: WheelEvent) {
    e.preventDefault();
    // Mouse wheels send lines or large pixel steps; trackpads send many small ones.
    const delta = e.deltaMode === 1 ? e.deltaY * 33 : e.deltaY;
    const [x, y] = local(e);
    view = zoomViewAt(view, width, height, Math.exp(-delta * 0.0018), x, y);
    settleSoon();
  }

  function ondblclick(e: MouseEvent) {
    const [x, y] = local(e);
    view = zoomViewAt(view, width, height, e.shiftKey ? 0.5 : 2, x, y);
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
    if (move) {
      view = panView(view, width, height, move[0], move[1]);
    } else if (e.key === "+" || e.key === "=") {
      view = zoomViewAt(view, width, height, 1.5, width / 2, height / 2);
    } else if (e.key === "-" || e.key === "_") {
      view = zoomViewAt(view, width, height, 1 / 1.5, width / 2, height / 2);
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
  class:pointing
  bind:this={box}
  tabindex="0"
  role="application"
  aria-label="World map. Drag or use the arrow keys to move it, scroll or plus and minus to zoom, Home to re-centre."
  {onpointerdown}
  {onpointermove}
  {onpointerup}
  onpointercancel={onpointerup}
  onpointerleave={() => {
    hover = null;
    hoverPoint = null;
    hoverHeat = [];
  }}
  {onwheel}
  {ondblclick}
  {onkeydown}
>
  <canvas bind:this={canvas} aria-hidden="true"></canvas>
  {#if !coarse && !detailed}
    <div class="map-loading">Loading map…</div>
  {/if}
</div>
