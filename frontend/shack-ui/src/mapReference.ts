// Reference lines and places for the map's labels: the International Date Line, the ITU
// regions (which the IARU's three regions follow), the continents as hams count them, and the
// spacing of latitude and longitude figures. Pure data and arithmetic, so it can be tested.

import { normaliseLon } from "./geo";

const RAD = Math.PI / 180;

/** A line as [longitude, latitude] pairs. Longitudes run on past 180° where a line crosses it,
 *  so that consecutive points are always close (180.4 rather than -179.6). */
export type Polyline = [number, number][];

// ---------------------------------------------------------------------------------------------
// The International Date Line

/** The International Date Line, north to south, from Natural Earth's 1:10m geographic lines
 *  (public domain), simplified to within about 2 km. It bends east through the Bering Strait,
 *  west round the Aleutians, a long way east round Kiribati's Line Islands, and east of Samoa,
 *  Tokelau, Tonga and the Chathams. */
export const DATE_LINE: Polyline = [
  [180, 90],
  [180, 75],
  [180.391, 74.752],
  [181.271, 74.292],
  [183.301, 73.113],
  [186.34, 71.242],
  [188.863, 69.558],
  [190.302, 68.516],
  [190.61, 68.248],
  [191, 68],
  [191, 65.5],
  [190.166, 65.117],
  [185.572, 62.7],
  [183.255, 61.407],
  [180.507, 59.806],
  [178.031, 58.3],
  [175.289, 56.564],
  [172.433, 54.676],
  [170, 53],
  [174.454, 50.821],
  [180, 48],
  [180, -2.509],
  [201.513, -2.509],
  [201.513, -0.228],
  [199.36, 1.498],
  [199.36, 4.937],
  [204.471, 4.937],
  [210, -9.909],
  [210, -11.645],
  [205.434, -11.645],
  [203.92, -5.842],
  [190.604, -5.842],
  [189.007, -9.428],
  [188.706, -11.057],
  [188.997, -13.968],
  [188.763, -14.431],
  [187.5, -15],
  [187.5, -45],
  [180, -51.005],
  [180, -90],
];

/** A line with extra points every `step` degrees along each segment, straight in latitude and
 *  longitude, so a map draws it as the straight-on-the-chart line it was given as rather than
 *  as great circles between its corners. */
export function densify(line: Polyline, step = 1): Polyline {
  const out: Polyline = [];
  for (let i = 0; i < line.length; i++) {
    const [x1, y1] = line[i]!;
    out.push([x1, y1]);
    const next = line[i + 1];
    if (!next) break;
    const [x2, y2] = next;
    const n = Math.ceil(Math.max(Math.abs(x2 - x1), Math.abs(y2 - y1)) / step);
    for (let k = 1; k < n; k++) out.push([x1 + ((x2 - x1) * k) / n, y1 + ((y2 - y1) * k) / n]);
  }
  return out;
}

// ---------------------------------------------------------------------------------------------
// ITU and IARU regions

/** Points along the great circle from a to b ([lon, lat]), `n` + 1 of them, ends included. */
export function greatCircle(a: [number, number], b: [number, number], n = 64): Polyline {
  const v = ([lon, lat]: [number, number]) => [
    Math.cos(lat * RAD) * Math.cos(lon * RAD),
    Math.cos(lat * RAD) * Math.sin(lon * RAD),
    Math.sin(lat * RAD),
  ];
  const p = v(a);
  const q = v(b);
  const omega = Math.acos(Math.min(1, Math.max(-1, p[0]! * q[0]! + p[1]! * q[1]! + p[2]! * q[2]!)));
  const out: Polyline = [];
  let last = a[0];
  for (let k = 0; k <= n; k++) {
    const t = k / n;
    const s = Math.sin(omega) < 1e-12 ? [1 - t, t] : [Math.sin((1 - t) * omega) / Math.sin(omega), Math.sin(t * omega) / Math.sin(omega)];
    const x = s[0]! * p[0]! + s[1]! * q[0]!;
    const y = s[0]! * p[1]! + s[1]! * q[1]!;
    const z = s[0]! * p[2]! + s[1]! * q[2]!;
    let lon = Math.atan2(y, x) / RAD;
    // Keep the longitudes running on from the last, across 180°
    while (lon - last > 180) lon -= 360;
    while (lon - last < -180) lon += 360;
    last = lon;
    out.push([lon, Math.atan2(z, Math.hypot(x, y)) / RAD]);
  }
  return out;
}

const TROPIC = 23.44;
/** The Bering Strait point of line C: 65°30′N on the US–Russia boundary. */
const BERING: [number, number] = [-168.975, 65.5];

/** The three lines dividing the ITU regions (Radio Regulations, article 5, section 1), north
 *  to south:
 *  - A, between regions 1 and 3: meridian 40°E down to 40°N; great circle to 60°E on the Tropic
 *    of Cancer; meridian 60°E to the South Pole.
 *  - B, between regions 1 and 2: meridian 10°W down to 72°N; great circle to 50°W 40°N; great
 *    circle to 20°W 10°S; meridian 20°W to the South Pole.
 *  - C, between regions 2 and 3: from the North Pole to the Bering Strait at 65°30′N; great
 *    circle to 165°E 50°N; great circle to 170°W 10°N; along 10°N to 120°W; meridian 120°W to
 *    the South Pole.
 *  Longitudes in C run on past 180° (165°E is 165, 170°W is 190). */
export const ITU_LINES: Record<"A" | "B" | "C", Polyline> = {
  A: [
    [40, 90],
    ...greatCircle([40, 40], [60, TROPIC]),
    [60, -90],
  ],
  B: [
    [-10, 90],
    ...greatCircle([-10, 72], [-50, 40]),
    ...greatCircle([-50, 40], [-20, -10]).slice(1),
    [-20, -90],
  ],
  C: [
    [BERING[0] + 360, 90],
    ...greatCircle([BERING[0] + 360, BERING[1]], [165, 50]),
    ...greatCircle([165, 50], [190, 10]).slice(1),
    [240, 10],
    [240, -90],
  ],
};

/** The parts of the lines that are a region boundary at sea. North of 40°N line A runs over
 *  Russia, Ukraine, Turkey and the Arctic north of Russia, all of which are region 1, so it is
 *  left out there; elsewhere the lines are drawn whole and a map clips them to the sea, the
 *  boundaries on land being those between countries in different regions (see
 *  `ituRegionOf`). */
export const ITU_SEA_LINES: Polyline[] = [ITU_LINES.A.slice(1), ITU_LINES.B, ITU_LINES.C];

/** Longitude of a line at a latitude, by straight interpolation between its points (which are
 *  close together along the great circles). For C, the first point east of 165°E in the run-on
 *  longitudes. Null if the line doesn't reach that latitude. */
function lonAt(line: Polyline, lat: number): number | null {
  for (let i = 0; i + 1 < line.length; i++) {
    const [x1, y1] = line[i]!;
    const [x2, y2] = line[i + 1]!;
    if ((lat <= y1 && lat >= y2) || (lat >= y1 && lat <= y2)) {
      if (y1 === y2) return Math.max(x1, x2);
      return x1 + ((lat - y1) / (y2 - y1)) * (x2 - x1);
    }
  }
  return null;
}

/** Entities that are in region 1 wherever they lie (the Radio Regulations put the whole of
 *  Russia, the Caucasus, Central Asia, Mongolia, Turkey and Ukraine, and the Arctic north of
 *  Russia, in region 1), and Iran, which is in region 3 although it straddles line A. Keyed by
 *  primary prefix, as the map's entity data has them. */
const REGION_BY_PREFIX: Record<string, 1 | 2 | 3> = {
  UA: 1, UA2: 1, UA9: 1, R1FJ: 1, UR: 1, EK: 1, "4J": 1, "4L": 1, UN: 1, UK: 1, EX: 1, EY: 1, EZ: 1,
  JT: 1, TA: 1, TA1: 1, EP: 3,
};

/** The ITU (and IARU) region of a place: by the entity it is in, where that decides it, or
 *  else by where it lies against lines A, B and C. */
export function ituRegionOf(lat: number, lon: number, prefix?: string): 1 | 2 | 3 {
  const fixed = prefix ? REGION_BY_PREFIX[prefix] : undefined;
  if (fixed) return fixed;
  const x = normaliseLon(lon);
  const a = lonAt(ITU_LINES.A, lat) ?? 40;
  const b = lonAt(ITU_LINES.B, lat) ?? -10;
  if (x >= b && x < a) return 1;
  // East of A and west of C, counting east from A in run-on longitudes
  const c = lonAt(ITU_LINES.C, lat) ?? 240;
  const east = x < a ? x + 360 : x;
  return east < c ? 3 : 2;
}

/** Where each region's name goes on the map: over open sea, near the middle of the region. */
export const REGION_LABELS: { region: 1 | 2 | 3; lat: number; lon: number }[] = [
  { region: 1, lat: 2, lon: 0 },
  { region: 2, lat: -5, lon: -100 },
  { region: 3, lat: -20, lon: 85 },
];

// ---------------------------------------------------------------------------------------------
// Continents

/** The continents as cluster spots and the awards count them (WAC), and where each is named:
 *  over the land, near its middle. */
export const CONTINENTS: { code: string; name: string; lat: number; lon: number }[] = [
  { code: "NA", name: "North America", lat: 47, lon: -100 },
  { code: "SA", name: "South America", lat: -12, lon: -60 },
  { code: "EU", name: "Europe", lat: 52, lon: 22 },
  { code: "AF", name: "Africa", lat: 6, lon: 20 },
  { code: "AS", name: "Asia", lat: 47, lon: 95 },
  { code: "OC", name: "Oceania", lat: -25, lon: 134 },
  { code: "AN", name: "Antarctica", lat: -80, lon: 45 },
];

// ---------------------------------------------------------------------------------------------
// Latitude and longitude figures

const STEPS = [90, 45, 30, 15, 10, 5, 2, 1, 0.5, 0.25] as const;

/** How many degrees apart to put latitude and longitude figures (and the lines they name) so
 *  they are at least `minPx` apart on screen, at this many pixels per degree. */
export function graticuleStep(pxPerDegree: number, minPx = 70): number {
  let best: number = STEPS[0];
  for (const s of STEPS) if (s * pxPerDegree >= minPx) best = s;
  return best;
}

/** A latitude or longitude figure for the edge of the map: `30°N`, `0°`, `45°30′E`. */
export function formatEdgeDegrees(value: number, axis: "lat" | "lon"): string {
  const v = axis === "lon" ? normaliseLon(value) : value;
  const whole = Math.round(Math.abs(v) * 60);
  if (whole === 0 || (axis === "lon" && whole === 180 * 60)) return whole === 0 ? "0°" : "180°";
  const d = Math.floor(whole / 60);
  const m = whole % 60;
  const side = axis === "lat" ? (v < 0 ? "S" : "N") : v < 0 ? "W" : "E";
  return m === 0 ? `${d}°${side}` : `${d}°${String(m).padStart(2, "0")}′${side}`;
}
