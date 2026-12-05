// Geographic helpers shared by every client that draws or measures on the globe: Maidenhead
// locators, great-circle distance and bearing, and where the sun is overhead.
//
// Latitudes are degrees north (south negative) and longitudes degrees east (west negative),
// as in the rest of the suite. Distances are kilometres on a spherical Earth, which is what
// amateur radio software conventionally uses; the error against the ellipsoid is under 0.5%.

/** Mean radius of the Earth, km. */
export const EARTH_RADIUS_KM = 6371.0088;
/** Half the Earth's circumference, the longest possible short path, km. */
export const HALF_CIRCUMFERENCE_KM = Math.PI * EARTH_RADIUS_KM;

const RAD = Math.PI / 180;
const DEG = 180 / Math.PI;

export interface LatLon {
  lat: number;
  lon: number;
}

/** Wraps a longitude into -180..180 (180 itself becomes -180). */
export function normaliseLon(lon: number): number {
  const wrapped = ((((lon + 180) % 360) + 360) % 360) - 180;
  return Object.is(wrapped, -0) ? 0 : wrapped;
}

// ---------------------------------------------------------------------------------------------
// Maidenhead locators

const LOCATOR = /^[A-R]{2}(?:[0-9]{2}(?:[A-X]{2}(?:[0-9]{2})?)?)?$/;

/** Whether the text is a Maidenhead locator of 2, 4, 6 or 8 characters (any letter case). */
export function isLocator(text: string): boolean {
  return LOCATOR.test(text.trim().toUpperCase());
}

/** The south-west corner and size, in degrees, of the cell a locator names. */
export function locatorBounds(
  locator: string,
): { south: number; west: number; height: number; width: number } | null {
  const loc = locator.trim().toUpperCase();
  if (!LOCATOR.test(loc)) return null;
  const code = (i: number) => loc.charCodeAt(i);
  let west = (code(0) - 65) * 20 - 180;
  let south = (code(1) - 65) * 10 - 90;
  let width = 20;
  let height = 10;
  if (loc.length >= 4) {
    width = 2;
    height = 1;
    west += (code(2) - 48) * width;
    south += (code(3) - 48) * height;
  }
  if (loc.length >= 6) {
    width /= 24;
    height /= 24;
    west += (code(4) - 65) * width;
    south += (code(5) - 65) * height;
  }
  if (loc.length >= 8) {
    width /= 10;
    height /= 10;
    west += (code(6) - 48) * width;
    south += (code(7) - 48) * height;
  }
  return { south, west, height, width };
}

/** The centre of the cell a locator names, or null if it isn't a locator. */
export function locatorToLatLon(locator: string): LatLon | null {
  const b = locatorBounds(locator);
  if (!b) return null;
  return { lat: b.south + b.height / 2, lon: b.west + b.width / 2 };
}

/** The locator of a point, `chars` long (2, 4, 6 or 8), in the usual `RF73lr` letter case. */
export function latLonToLocator(lat: number, lon: number, chars: 2 | 4 | 6 | 8 = 6): string {
  // Keep the poles and the antimeridian inside the last cell rather than off the grid.
  let x = Math.min(Math.max(normaliseLon(lon) + 180, 0), 360 - 1e-9);
  let y = Math.min(Math.max(lat + 90, 0), 180 - 1e-9);
  const letter = (n: number, base: number) => String.fromCharCode(base + Math.floor(n));
  let out = letter(x / 20, 65) + letter(y / 10, 65);
  x %= 20;
  y %= 10;
  if (chars >= 4) {
    out += String(Math.floor(x / 2)) + String(Math.floor(y));
    x %= 2;
    y %= 1;
  }
  if (chars >= 6) {
    out += letter(x / (2 / 24), 97) + letter(y / (1 / 24), 97);
    x %= 2 / 24;
    y %= 1 / 24;
  }
  if (chars >= 8) {
    out += String(Math.floor(x / (2 / 240))) + String(Math.floor(y / (1 / 240)));
  }
  return out;
}

// ---------------------------------------------------------------------------------------------
// Great circles

/** Short-path distance between two points, km. */
export function distanceKm(a: LatLon, b: LatLon): number {
  const dLat = (b.lat - a.lat) * RAD;
  const dLon = (b.lon - a.lon) * RAD;
  const h =
    Math.sin(dLat / 2) ** 2 + Math.cos(a.lat * RAD) * Math.cos(b.lat * RAD) * Math.sin(dLon / 2) ** 2;
  return 2 * EARTH_RADIUS_KM * Math.asin(Math.min(1, Math.sqrt(h)));
}

/** Initial short-path bearing from `a` towards `b`, degrees clockwise from true north, 0..360. */
export function bearingDeg(a: LatLon, b: LatLon): number {
  const φ1 = a.lat * RAD;
  const φ2 = b.lat * RAD;
  const Δλ = (b.lon - a.lon) * RAD;
  const y = Math.sin(Δλ) * Math.cos(φ2);
  const x = Math.cos(φ1) * Math.sin(φ2) - Math.sin(φ1) * Math.cos(φ2) * Math.cos(Δλ);
  return (Math.atan2(y, x) * DEG + 360) % 360;
}

/** The point reached by travelling `km` from `from` along the great circle that starts on
 *  `bearing` (degrees true). */
export function destination(from: LatLon, bearing: number, km: number): LatLon {
  const δ = km / EARTH_RADIUS_KM;
  const θ = bearing * RAD;
  const φ1 = from.lat * RAD;
  const λ1 = from.lon * RAD;
  const sinφ2 = Math.sin(φ1) * Math.cos(δ) + Math.cos(φ1) * Math.sin(δ) * Math.cos(θ);
  const φ2 = Math.asin(Math.max(-1, Math.min(1, sinφ2)));
  const λ2 =
    λ1 + Math.atan2(Math.sin(θ) * Math.sin(δ) * Math.cos(φ1), Math.cos(δ) - Math.sin(φ1) * sinφ2);
  return { lat: φ2 * DEG, lon: normaliseLon(λ2 * DEG) };
}

export interface Path {
  /** Short-path distance, km. */
  shortKm: number;
  /** Short-path beam heading, degrees true. */
  shortBearing: number;
  /** Long-path distance, km. */
  longKm: number;
  /** Long-path beam heading, degrees true. */
  longBearing: number;
}

/** Short- and long-path distance and beam heading from `from` to `to`. */
export function pathBetween(from: LatLon, to: LatLon): Path {
  const shortKm = distanceKm(from, to);
  const shortBearing = bearingDeg(from, to);
  return {
    shortKm,
    shortBearing,
    longKm: 2 * HALF_CIRCUMFERENCE_KM - shortKm,
    longBearing: (shortBearing + 180) % 360,
  };
}

// ---------------------------------------------------------------------------------------------
// The sun

/** Where the sun is overhead at a moment, and its declination. Accurate to about 0.01°
 *  between 1950 and 2050 (the Astronomical Almanac's low-precision formulae), far better
 *  than a map can show. */
export function subsolarPoint(when: Date): LatLon {
  const n = when.getTime() / 86_400_000 + 2440587.5 - 2451545.0; // days since J2000.0
  const L = 280.46 + 0.9856474 * n; // mean longitude
  const g = (357.528 + 0.9856003 * n) * RAD; // mean anomaly
  const λ = (L + 1.915 * Math.sin(g) + 0.02 * Math.sin(2 * g)) * RAD; // ecliptic longitude
  const ε = (23.439 - 0.0000004 * n) * RAD; // obliquity of the ecliptic
  const declination = Math.asin(Math.sin(ε) * Math.sin(λ)) * DEG;
  const rightAscension = Math.atan2(Math.cos(ε) * Math.sin(λ), Math.cos(λ)) * DEG;
  const gmst = 280.46061837 + 360.98564736629 * n; // Greenwich mean sidereal time, degrees
  return { lat: declination, lon: normaliseLon(rightAscension - gmst) };
}

/** The sun's elevation above the horizon at a place, degrees (negative when below). Ignores
 *  refraction, so it reads about half a degree low right at sunrise and sunset. */
export function sunElevation(at: LatLon, when: Date): number {
  const sun = subsolarPoint(when);
  return 90 - distanceKm(at, sun) / EARTH_RADIUS_KM / RAD;
}

/** The point on the opposite side of the Earth. */
export function antipode(p: LatLon): LatLon {
  return { lat: -p.lat, lon: normaliseLon(p.lon + 180) };
}

// ---------------------------------------------------------------------------------------------
// Display

/** `41.27°S 173.28°E` */
export function formatLatLon(p: LatLon, decimals = 2): string {
  const lat = `${Math.abs(p.lat).toFixed(decimals)}°${p.lat < 0 ? "S" : "N"}`;
  const lon = `${Math.abs(p.lon).toFixed(decimals)}°${p.lon < 0 ? "W" : "E"}`;
  return `${lat} ${lon}`;
}

/** `173°E`, `120°W`, `0°` */
export function formatLongitude(lon: number): string {
  const l = Math.round(normaliseLon(lon));
  if (l === 0 || l === -180) return l === 0 ? "0°" : "180°";
  return `${Math.abs(l)}°${l < 0 ? "W" : "E"}`;
}

/** Whether a box `b` (west, south, east, north, as d3's geoBounds gives it: east < west when
 *  it crosses 180°) meets the visible area (`west` may be below -180 and `east` above 180 when
 *  the view crosses the antimeridian). */
export function boundsMeet(
  b: [number, number, number, number],
  west: number,
  south: number,
  east: number,
  north: number,
): boolean {
  if (b[3] < south || b[1] > north) return false;
  if (east - west >= 360) return true;
  const spans: [number, number][] = b[0] <= b[2] ? [[b[0], b[2]]] : [[b[0], 180], [-180, b[2]]];
  return spans.some(([w, e]) => [-360, 0, 360].some((k) => w + k <= east && e + k >= west));
}

/** How a station was placed: by a locator (from its own messages or one supplied), by the
 *  locator in its callbook answer, or at the middle of its country. */
export type PlacedBy = "grid" | "callbook" | "dxcc";

export interface Placed extends LatLon {
  by: PlacedBy;
}

/** Where a station is, the one way every screen works it out, so the distance and heading
 *  agree everywhere: a position from what the station sent or its callbook, then a locator
 *  supplied (WSJT-X's DX Grid, or one typed), then the position the server worked out from its
 *  country, then the middle of its country. */
export function placeStation(options: {
  /** Where the server placed the station from what it heard (a decode, a spot). */
  heard?: { lat: number; lon: number; source: PlacedBy } | null;
  /** A locator from elsewhere: WSJT-X's DX Grid, or the form's Grid. */
  grid?: string | null;
  /** The middle of the station's country. */
  entity?: LatLon | null;
}): Placed | null {
  const { heard, grid, entity } = options;
  if (heard && heard.source !== "dxcc") return { lat: heard.lat, lon: heard.lon, by: heard.source };
  const fromGrid = grid ? locatorToLatLon(grid.trim()) : null;
  if (fromGrid) return { ...fromGrid, by: "grid" };
  if (heard) return { lat: heard.lat, lon: heard.lon, by: "dxcc" };
  return entity ? { lat: entity.lat, lon: entity.lon, by: "dxcc" } : null;
}

/** Whether two spans of longitude overlap, either of which may cross the date line. */
export function lonOverlap(w1: number, e1: number, w2: number, e2: number): boolean {
  const span = (w: number, e: number) => {
    let width = e - w;
    while (width < 0) width += 360;
    return width;
  };
  const a = span(w1, e1);
  const b = span(w2, e2);
  if (a >= 359.9 || b >= 359.9) return true;
  let d = (w2 - w1) % 360;
  if (d < 0) d += 360;
  return d <= a || d + b >= 360;
}
