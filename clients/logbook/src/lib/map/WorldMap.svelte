<!--
  A world map in the Mercator projection, drawn on a canvas.

  Drag to move it (sideways turns the globe, so any longitude can be in the middle), scroll or
  pinch to zoom about the pointer, double-click to zoom in (Shift+double-click to zoom out).
  With the map focused, the arrow keys move it, + and - zoom, and Home asks the parent to
  re-centre it.

  Layers, drawn bottom to top: sea, graticule, land and borders, night and twilight with the
  greyline, Maidenhead grid, distance rings, paths and points, the path to the pointer, and
  the station.

  Points come from any source (see MapPoint in @shacksuite/ui). Nothing is told by colour
  alone, so the map reads for people with colour blindness and in print:
  - shape says where a point came from: circle a cluster spot, diamond a station WSJT-X heard,
    square a station in the log, triangle a station that reported hearing you to PSK Reporter;
  - colour and size say how much a station is needed: largest for a new entity, band or mode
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
  import { geoCircle, geoGraticule, geoMercator, geoPath, type GeoPermissibleObjects } from "d3-geo";
  import {
    antipode,
    clampView,
    destination,
    EARTH_RADIUS_KM,
    panView,
    pointAt,
    subsolarPoint,
    viewScale,
    zoomViewAt,
    type LatLon,
    type MapPoint,
    type MapTone,
    type MercatorView,
  } from "@shacksuite/ui";
  import { loadCoarseWorld, loadDetailedWorld, type WorldShapes } from "./worldData";
  import type { MapLayers } from "./prefs.svelte";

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

  // While something moves (the path being worked, a caller's ring), redraw about 30 times a
  // second; otherwise only when something changes.
  $effect(() => {
    if ((!working && calling.length === 0) || reducedMotion) return;
    let last = 0;
    let id = 0;
    const tick = (t: number) => {
      if (t - last >= 33) {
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

  // Redraw when anything drawn changes, at most once per frame.
  let frame = 0;
  $effect(() => {
    void [view, layers.greyline, layers.grid, layers.rings, layers.paths, home, homeLabel, points, now, hover, hoverPoint];
    void [width, height, coarse, detailed, moving, themeVersion, working, calling];
    cancelAnimationFrame(frame);
    frame = requestAnimationFrame(draw);
    return () => cancelAnimationFrame(frame);
  });

  // ------------------------------------------------------------------------------------------
  // Drawing

  function colours() {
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
    const projection = geoMercator()
      .rotate([-view.centreLon, 0])
      .scale(scale)
      .translate([width / 2, height / 2 + view.centreY * scale])
      .precision(0.4);
    const path = geoPath(projection, ctx);
    const shape = (o: GeoPermissibleObjects) => {
      ctx.beginPath();
      path(o);
    };
    const project = (p: LatLon) => projection([p.lon, p.lat]);

    // Sea
    const sea = ctx.createLinearGradient(0, 0, 0, height);
    sea.addColorStop(0, c.seaTop);
    sea.addColorStop(1, c.seaBottom);
    ctx.fillStyle = sea;
    ctx.fillRect(0, 0, width, height);

    // Graticule, when the grid isn't standing in for it
    if (!layers.grid) {
      shape(geoGraticule().step([15, 15])());
      ctx.strokeStyle = c.graticule;
      ctx.lineWidth = 1;
      ctx.stroke();
    }

    // Land
    const world = (moving ? coarse : detailed) ?? coarse ?? detailed;
    if (world) {
      shape(world.land);
      ctx.fillStyle = c.land;
      ctx.fill();
      ctx.strokeStyle = c.coast;
      ctx.lineWidth = 0.8;
      ctx.stroke();
      shape(world.borders);
      ctx.strokeStyle = c.border;
      ctx.lineWidth = 0.6;
      ctx.stroke();
    }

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
      const terminator = geoCircle().center([dark.lon, dark.lat]).radius(90)();
      shape(terminator);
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
      }
    }

    // Maidenhead grid
    if (layers.grid) drawGrid(ctx, c, shape, project, scale);

    // Distance rings around the station
    if (layers.rings && home) {
      ctx.setLineDash([4, 4]);
      ctx.strokeStyle = c.ring;
      ctx.lineWidth = 1;
      ctx.font = `11px ${c.sans}`;
      ctx.textAlign = "center";
      ctx.textBaseline = "middle";
      for (const km of RING_KM) {
        shape(geoCircle().center([home.lon, home.lat]).radius((km / EARTH_RADIUS_KM) * (180 / Math.PI))());
        ctx.stroke();
      }
      ctx.setLineDash([]);
      for (const km of RING_KM) {
        const at = project(destination(home, 45, km));
        if (at) label(ctx, `${(km / 1000).toLocaleString()}k km`, at[0], at[1], c.ring, c.halo);
      }
    }

    // Points: great-circle paths from the station first, then the marks on top
    const order = [...points].sort((p, q) => q.rank - p.rank);
    if (home && layers.paths) {
      ctx.lineWidth = 1.2;
      for (const point of order) {
        if (point.source === "log") continue; // the log can hold thousands: marks only
        shape({ type: "LineString", coordinates: [[home.lon, home.lat], [point.lon, point.lat]] });
        ctx.strokeStyle = toneColour(point.tone, c);
        ctx.globalAlpha = point.rank <= 1 ? 0.5 : 0.2;
        ctx.stroke();
      }
      ctx.globalAlpha = 1;
    }
    // The station being worked in WSJT-X: a bold path on a halo, its dashes marching from here
    // to there (standing still for those who ask for less motion). Drawn whether or not the
    // Paths layer is on.
    const animate = !reducedMotion;
    const phase = performance.now();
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

    const crowded = order.length > 60;
    drawn = [];
    for (const point of order) {
      const p = project(point);
      if (!p || p[0] < -20 || p[0] > width + 20 || p[1] < -20 || p[1] > height + 20) continue;
      const colour = toneColour(point.tone, c);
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
      drawn.push({ point, x: p[0], y: p[1] });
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

    // Callsigns, most interesting first, skipping any that would overlap one already drawn
    ctx.textAlign = "left";
    ctx.textBaseline = "middle";
    const taken: [number, number, number, number][] = [];
    const free = (x: number, y: number, w: number, h: number) =>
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
    const boldLabel = (text: string, x: number, y: number) => {
      ctx.font = `700 12px ${c.mono}`;
      const w = ctx.measureText(text).width + 4;
      taken.push([x, y - 8, w, 16]);
      label(ctx, text, x, y, c.text, c.halo);
    };
    for (const caller of calling) {
      const p = project(caller);
      if (!p) continue;
      ring(p[0], p[1], 10);
      if (animate) {
        const grow = (phase % 1500) / 1500;
        ring(p[0], p[1], 10 + 12 * grow, 1 - grow);
      } else {
        ring(p[0], p[1], 15);
      }
      boldLabel(`${caller.call} calling`, p[0] + (animate ? 14 : 19), p[1]);
    }
    if (working && !calling.some((k) => k.call === working.call)) {
      const p = project(working);
      if (p) {
        ring(p[0], p[1], 10);
        boldLabel(working.call, p[0] + 14, p[1]);
      }
    }
    for (const { point, x, y } of [...drawn].reverse()) {
      if (crowded && point.rank > 1 && view.zoom < 2.5) continue;
      // Labels are text-coloured for legibility; the mark beside each one carries its meaning.
      // Needed stations are labelled in bold.
      ctx.font = `${point.rank <= 1 ? 700 : 500} 11px ${c.mono}`;
      const w = ctx.measureText(point.call).width + 4;
      const lx = x + radius(point, crowded) + (point.approximate ? 8 : 4);
      if (!free(lx, y - 7, w, 14)) continue;
      taken.push([lx, y - 7, w, 14]);
      label(ctx, point.call, lx, y, c.text, c.halo);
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
    // Fields (20° × 10°)
    shape(geoGraticule().extent([[-180, -90], [180.001, 90.001]]).step([20, 10])());
    ctx.strokeStyle = c.grid;
    ctx.lineWidth = 1;
    ctx.stroke();

    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    const letter = (n: number) => String.fromCharCode(65 + n);

    // Labels: squares when there is room, otherwise fields
    if (squareWidth >= 44) {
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
