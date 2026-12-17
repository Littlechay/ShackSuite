// Where a label goes in a place: the middle of its largest piece of land.

import { geoArea, geoCentroid } from "d3-geo";
import type { Feature, MultiPolygon, Polygon } from "geojson";

/** The middle of the largest polygon of a shape, and that polygon's area. */
export function labelAnchor(shape: Feature<Polygon | MultiPolygon> | Polygon | MultiPolygon): {
  lat: number;
  lon: number;
  area: number;
} | null {
  const geometry = "geometry" in shape ? shape.geometry : shape;
  if (!geometry) return null;
  const polygons = geometry.type === "Polygon" ? [geometry.coordinates] : geometry.coordinates;
  let best: Polygon | null = null;
  let bestArea = -1;
  for (const coordinates of polygons) {
    const polygon: Polygon = { type: "Polygon", coordinates };
    const area = geoArea(polygon);
    // geoArea of a ring wound the wrong way is the rest of the globe: skip those.
    if (area > 2 * Math.PI) continue;
    if (area > bestArea) {
      best = polygon;
      bestArea = area;
    }
  }
  if (!best) return null;
  const [lon, lat] = geoCentroid(best);
  return Number.isFinite(lon) && Number.isFinite(lat) ? { lat, lon, area: bestArea } : null;
}
