// The aurora forecast (NOAA SWPC's OVATION model, from the server): the chance of seeing
// aurora overhead in each one-degree cell. The map draws each cell as a soft glow; this
// looks up the chance under the pointer.

import type { AuroraMap } from "./api";

/** From this chance (per cent) aurora is likely to be seen overhead, and the map stripes it. */
export const AURORA_LIKELY = 10;

const indexCache = new WeakMap<AuroraMap, Map<string, number>>();

/** The chance of aurora (per cent) at a place, or 0 where the forecast has nothing. */
export function auroraAt(map: AuroraMap, lat: number, lon: number): number {
  let index = indexCache.get(map);
  if (!index) {
    index = new Map();
    for (const [x, y, chance] of map.cells) if (chance !== undefined) index.set(`${x},${y}`, chance);
    indexCache.set(map, index);
  }
  const x = ((((Math.round(lon) + 180) % 360) + 360) % 360) - 180;
  return index.get(`${x},${Math.round(lat)}`) ?? 0;
}
