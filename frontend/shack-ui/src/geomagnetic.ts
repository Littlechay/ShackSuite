// The magnetic dip equator: where the Earth's field is horizontal (inclination 0°). Trans-
// equatorial propagation (TEP) on HF and 6 m runs between stations placed either side of it,
// so it is drawn on the map. Worked out from IGRF-14 for the date, at the Earth's surface.

import { IGRF_DEGREE, IGRF_EPOCHS, IGRF_G, IGRF_H } from "./igrfCoefficients";

const RAD = Math.PI / 180;

/** The year as a decimal (2026.96). */
function decimalYear(when: Date): number {
  const y = when.getUTCFullYear();
  const start = Date.UTC(y, 0, 1);
  const end = Date.UTC(y + 1, 0, 1);
  return y + (when.getTime() - start) / (end - start);
}

/** The coefficients for a date: the 2025 model moved on linearly towards the 2030 prediction
 *  (and held at either end outside those years). */
function coefficients(when: Date): { g: number[]; h: number[] } {
  const [a, b] = IGRF_EPOCHS;
  const t = Math.min(1, Math.max(0, (decimalYear(when) - a) / (b - a)));
  const mix = (x: readonly number[], y: readonly number[]) => x.map((v, i) => v + (y[i]! - v) * t);
  return { g: mix(IGRF_G[0], IGRF_G[1]), h: mix(IGRF_H[0], IGRF_H[1]) };
}

/** Schmidt semi-normalised associated Legendre functions P(n, m) of x = cos(colatitude),
 *  as a flat array in the coefficients' order (n = 1.., m = 0..n). */
function legendre(x: number): number[] {
  const N = IGRF_DEGREE;
  const s = Math.sqrt(Math.max(0, 1 - x * x));
  // P[n][m], unnormalised (no Condon-Shortley phase)
  const P: number[][] = [];
  for (let n = 0; n <= N; n++) P.push(new Array<number>(n + 1).fill(0));
  for (let m = 0; m <= N; m++) {
    // P(m, m) = (2m-1)!! s^m
    let pmm = 1;
    for (let k = 1; k <= m; k++) pmm *= (2 * k - 1) * s;
    P[m]![m] = pmm;
    if (m + 1 <= N) P[m + 1]![m] = x * (2 * m + 1) * pmm;
    for (let n = m + 2; n <= N; n++) {
      P[n]![m] = ((2 * n - 1) * x * P[n - 1]![m]! - (n + m - 1) * P[n - 2]![m]!) / (n - m);
    }
  }
  const out: number[] = [];
  for (let n = 1; n <= N; n++) {
    for (let m = 0; m <= n; m++) {
      let norm = 1;
      if (m > 0) {
        // sqrt(2 (n-m)! / (n+m)!)
        let ratio = 1;
        for (let k = n - m + 1; k <= n + m; k++) ratio /= k;
        norm = Math.sqrt(2 * ratio);
      }
      out.push(norm * P[n]![m]!);
    }
  }
  return out;
}

/** The field's downward component at the surface, in nT (positive where a compass needle dips
 *  north end down, as in the northern hemisphere). Geocentric latitude, which differs from the
 *  geodetic by under 0.2° and not at all at the equator. */
export function fieldDownNt(lat: number, lon: number, when: Date): number {
  const { g, h } = coefficients(when);
  const P = legendre(Math.cos((90 - lat) * RAD));
  let br = 0;
  let i = 0;
  for (let n = 1; n <= IGRF_DEGREE; n++) {
    let sum = 0;
    for (let m = 0; m <= n; m++, i++) {
      sum += (g[i]! * Math.cos(m * lon * RAD) + h[i]! * Math.sin(m * lon * RAD)) * P[i]!;
    }
    br += (n + 1) * sum;
  }
  return -br;
}

/** The dip equator for a date, west to east every `step` degrees of longitude, as
 *  [longitude, latitude] pairs. Found within 30° of the geographic equator, where it always
 *  lies. */
export function dipEquator(when: Date, step = 2): [number, number][] {
  const out: [number, number][] = [];
  for (let lon = -180; lon <= 180; lon += step) {
    let south = -30;
    let north = 30;
    let zs = fieldDownNt(south, lon, when);
    if (zs * fieldDownNt(north, lon, when) > 0) continue;
    for (let k = 0; k < 30; k++) {
      const mid = (south + north) / 2;
      const zm = fieldDownNt(mid, lon, when);
      if (zm * zs > 0) {
        south = mid;
        zs = zm;
      } else north = mid;
    }
    out.push([lon, (south + north) / 2]);
  }
  return out;
}
