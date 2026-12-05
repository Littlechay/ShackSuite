// The state of a world map in the Mercator projection, and how dragging and zooming change it.
// Kept free of any drawing library so it can be tested on its own; a map component turns it
// into a projection (for d3-geo: `geoMercator().rotate([-centreLon, 0]).scale(scale)
// .translate([width / 2, height / 2 + centreY * scale])`).
//
// At zoom 1 the world's width fills the box. A wide box can zoom out further, until the
// whole world (to the usual Mercator limit of about 85°) fits its height, and the map then
// repeats the world sideways to fill the width. It can't be dragged so far north or south
// that empty space shows. Dragging sideways turns the globe, so it never runs out: the map can be centred
// on any longitude, which is what puts the Pacific in the middle for a station in New Zealand.

import { normaliseLon, type LatLon } from "./geo";

export interface MercatorView {
  /** Longitude at the centre of the map, degrees east. */
  centreLon: number;
  /** Mercator y at the centre (0 is the equator, ±π is about ±85°). */
  centreY: number;
  /** 1 shows the whole world; 2 is twice as close, and so on. */
  zoom: number;
}

/** The zoom that shows the whole world across the box. A wide box can go below it: see
 *  [`minZoom`]. */
export const MIN_ZOOM = 1;

/** The lowest zoom for a box: 1, or less for a box wider than it is tall, so that the whole
 *  world from about 85° north to 85° south fits its height. */
export function minZoom(width: number, height: number): number {
  const longest = Math.max(width, height, 1);
  return Math.min(MIN_ZOOM, Math.max(height, 1) / longest);
}
/** Close enough to see six-character locator squares (5′ × 2.5′). Past zoom 5 the map draws
 *  the bundled 1:10m coastline; it is coarse this close, but the squares are exact. */
export const MAX_ZOOM = 160;

const DEG = 180 / Math.PI;

/** Mercator y for a latitude in degrees. */
export function mercatorY(lat: number): number {
  const φ = (Math.max(-89.9, Math.min(89.9, lat)) * Math.PI) / 180;
  return Math.log(Math.tan(Math.PI / 4 + φ / 2));
}

/** Latitude in degrees for a Mercator y. */
export function latitudeAt(y: number): number {
  return (2 * Math.atan(Math.exp(y)) - Math.PI / 2) * DEG;
}

/** A view centred on a point, at a zoom. */
export function viewCentredOn(centre: LatLon, zoom = MIN_ZOOM): MercatorView {
  return { centreLon: normaliseLon(centre.lon), centreY: mercatorY(centre.lat), zoom };
}

/** Pixels per radian of longitude for a view drawn in a box of this size. */
export function viewScale(view: MercatorView, width: number, height: number): number {
  return (Math.max(width, height, 1) / (2 * Math.PI)) * view.zoom;
}

/** The view adjusted so it fills the box: zoom within limits, no empty space above or below,
 *  longitude in -180..180. */
export function clampView(view: MercatorView, width: number, height: number): MercatorView {
  const zoom = Math.min(MAX_ZOOM, Math.max(minZoom(width, height), view.zoom));
  const clamped = { ...view, zoom };
  const scale = viewScale(clamped, width, height);
  const room = Math.max(0, Math.PI - height / 2 / scale);
  return {
    centreLon: normaliseLon(view.centreLon),
    centreY: Math.max(-room, Math.min(room, view.centreY)),
    zoom,
  };
}

/** The point under a pixel (x right, y down from the top left of the box). */
export function pointAt(view: MercatorView, width: number, height: number, x: number, y: number): LatLon {
  const scale = viewScale(view, width, height);
  return {
    lat: latitudeAt(view.centreY - (y - height / 2) / scale),
    lon: normaliseLon(view.centreLon + ((x - width / 2) / scale) * DEG),
  };
}

/** The view after dragging the map by (dx, dy) pixels: the ground follows the pointer. */
export function panView(view: MercatorView, width: number, height: number, dx: number, dy: number): MercatorView {
  const scale = viewScale(view, width, height);
  return clampView(
    { ...view, centreLon: view.centreLon - (dx / scale) * DEG, centreY: view.centreY + dy / scale },
    width,
    height,
  );
}

/** The view after zooming by `factor` about a pixel, which stays over the same place. */
export function zoomViewAt(
  view: MercatorView,
  width: number,
  height: number,
  factor: number,
  x: number,
  y: number,
): MercatorView {
  const zoom = Math.min(MAX_ZOOM, Math.max(minZoom(width, height), view.zoom * factor));
  const scale = viewScale(view, width, height);
  const after = viewScale({ ...view, zoom }, width, height);
  // The point under the pixel, in unwrapped units so the arithmetic doesn't jump at ±180°.
  const lon = view.centreLon + ((x - width / 2) / scale) * DEG;
  const my = view.centreY - (y - height / 2) / scale;
  return clampView(
    {
      zoom,
      centreLon: lon - ((x - width / 2) / after) * DEG,
      centreY: my + (y - height / 2) / after,
    },
    width,
    height,
  );
}
