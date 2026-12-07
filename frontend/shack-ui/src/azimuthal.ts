// The azimuthal equidistant ("great circle") map: centred on the station, north up, with
// every place at its true distance and bearing from the station. Great circles through the
// station are straight lines out from the middle, so a beam heading reads straight off it,
// and the edge of the disc is the station's antipode.
//
// The map is always centred on the station and only zooms. At zoom 1 the whole world fills
// a disc a little smaller than the box, leaving room round it for the bearing ring.

import { HALF_CIRCUMFERENCE_KM } from "./geo";

/** Room left round the disc, in pixels, for the bearing ring's figures. */
export const AZ_MARGIN = 30;
export const AZ_MIN_ZOOM = 1;
export const AZ_MAX_ZOOM = 80;

/** The radius of the bearing ring (and of the world at zoom 1), in pixels. */
export function azRingRadius(width: number, height: number): number {
  return Math.max(40, Math.min(width, height) / 2 - AZ_MARGIN);
}

/** d3's scale for the projection: pixels per radian of distance from the station. */
export function azScale(zoom: number, width: number, height: number): number {
  return (azRingRadius(width, height) / Math.PI) * zoom;
}

export function clampAzZoom(zoom: number): number {
  return Math.min(AZ_MAX_ZOOM, Math.max(AZ_MIN_ZOOM, Number.isFinite(zoom) ? zoom : 1));
}

/** How far it is from the station to the bearing ring at this zoom, in km. */
export function azRingKm(zoom: number): number {
  return HALF_CIRCUMFERENCE_KM / clampAzZoom(zoom);
}

const RING_STEPS = [50, 100, 250, 500, 1000, 2500, 5000];

/** The distance rings to draw at this zoom (km), every so often out to the bearing ring:
 *  between three and eight of them, at round figures. */
export function azRingsKm(zoom: number): number[] {
  const reach = azRingKm(zoom);
  const step = RING_STEPS.find((s) => reach / s <= 8.5) ?? 5000;
  const rings: number[] = [];
  for (let km = step; km < reach - step * 0.15; km += step) rings.push(km);
  return rings;
}

/** A point on screen at a bearing (degrees from true north, clockwise) and a radius
 *  (pixels) from the middle. North is up. */
export function atBearing(cx: number, cy: number, bearing: number, radius: number): [number, number] {
  const a = (bearing * Math.PI) / 180;
  return [cx + radius * Math.sin(a), cy - radius * Math.cos(a)];
}

/** The bearing (degrees, 0 to 360) of a point on screen from the middle. */
export function bearingOf(cx: number, cy: number, x: number, y: number): number {
  return (((Math.atan2(x - cx, cy - y) * 180) / Math.PI) % 360 + 360) % 360;
}

/** "N", "NE", … for the bearing ring's main points, or null between them. */
export function compassPoint(bearing: number): string | null {
  const names: Record<number, string> = { 0: "N", 90: "E", 180: "S", 270: "W" };
  return names[((Math.round(bearing) % 360) + 360) % 360] ?? null;
}
