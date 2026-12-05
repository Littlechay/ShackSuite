import { describe, expect, it } from "vitest";
import {
  clampView,
  latitudeAt,
  MAX_ZOOM,
  minZoom,
  mercatorY,
  panView,
  pointAt,
  viewCentredOn,
  viewScale,
  zoomViewAt,
} from "./mercator";

const W = 1200;
const H = 700;

describe("Mercator view", () => {
  it("converts latitude both ways", () => {
    for (const lat of [-80, -41.27, 0, 12.5, 51.5, 85]) {
      expect(latitudeAt(mercatorY(lat))).toBeCloseTo(lat, 9);
    }
    expect(mercatorY(85.0511287798)).toBeCloseTo(Math.PI, 6);
  });

  it("fills the box at the lowest zoom", () => {
    const view = clampView(viewCentredOn({ lat: 60, lon: 0 }), W, H);
    // The world is exactly as wide as the box, and the view can't move up or down
    // further than the top and bottom edges allow.
    expect(viewScale(view, W, H) * 2 * Math.PI).toBeCloseTo(W, 9);
    const top = pointAt(view, W, H, W / 2, 0);
    expect(top.lat).toBeLessThanOrEqual(85.06);
    expect(pointAt(view, W, H, W / 2, 0).lat).toBeCloseTo(85.0511, 3);
  });

  it("puts the centre longitude in the middle", () => {
    const view = clampView(viewCentredOn({ lat: -41.27, lon: 173.28 }, 4), W, H);
    const middle = pointAt(view, W, H, W / 2, H / 2);
    expect(middle.lon).toBeCloseTo(173.28, 9);
    expect(middle.lat).toBeCloseTo(-41.27, 9);
  });

  it("turns the globe without limit when dragged sideways", () => {
    let view = clampView(viewCentredOn({ lat: 0, lon: 170 }), W, H);
    // Dragging left moves the map left, so places further east come into the middle.
    view = panView(view, W, H, -W / 18, 0); // an eighteenth of the width: 20° at zoom 1
    expect(view.centreLon).toBeCloseTo(-170, 9);
    view = panView(view, W, H, -W, 0); // a whole turn
    expect(view.centreLon).toBeCloseTo(-170, 9);
  });

  it("keeps the ground under the pointer while dragging up and down", () => {
    const start = clampView(viewCentredOn({ lat: 0, lon: 0 }, 3), W, H);
    const before = pointAt(start, W, H, 600, 400);
    const after = panView(start, W, H, 0, 50);
    expect(pointAt(after, W, H, 600, 450).lat).toBeCloseTo(before.lat, 9);
  });

  it("won't drag past the top of the world", () => {
    const view = panView(clampView(viewCentredOn({ lat: 0, lon: 0 }, 2), W, H), W, H, 0, 100_000);
    expect(pointAt(view, W, H, W / 2, 0).lat).toBeCloseTo(85.0511, 3);
  });

  it("zooms about the pointer", () => {
    const view = clampView(viewCentredOn({ lat: 20, lon: 100 }, 2), W, H);
    const before = pointAt(view, W, H, 900, 300);
    const zoomed = zoomViewAt(view, W, H, 1.5, 900, 300);
    expect(zoomed.zoom).toBeCloseTo(3, 9);
    const after = pointAt(zoomed, W, H, 900, 300);
    expect(after.lat).toBeCloseTo(before.lat, 9);
    expect(after.lon).toBeCloseTo(before.lon, 9);
  });

  it("zooms about the pointer across the antimeridian", () => {
    const view = clampView(viewCentredOn({ lat: 0, lon: 175 }, 2), W, H);
    const before = pointAt(view, W, H, 1100, 350);
    expect(before.lon).toBeLessThan(0); // the right of the map is past 180°
    const after = pointAt(zoomViewAt(view, W, H, 2, 1100, 350), W, H, 1100, 350);
    expect(after.lon).toBeCloseTo(before.lon, 9);
  });

  it("zooms out on a wide box until the whole world fits its height", () => {
    expect(minZoom(W, H)).toBeCloseTo(H / W, 9);
    expect(minZoom(700, 1200)).toBe(1);
    const out = zoomViewAt(viewCentredOn({ lat: 50, lon: 0 }, 1), W, H, 0.1, 10, 10);
    expect(out.zoom).toBeCloseTo(H / W, 9);
    // The world is exactly as tall as the box, and centred on the equator.
    expect(viewScale(out, W, H) * 2 * Math.PI).toBeCloseTo(H, 9);
    expect(out.centreY).toBeCloseTo(0, 9);
    expect(pointAt(out, W, H, W / 2, 0).lat).toBeCloseTo(85.0511, 3);
    expect(pointAt(out, W, H, W / 2, H).lat).toBeCloseTo(-85.0511, 3);
  });

  it("limits the zoom", () => {
    const out = zoomViewAt(viewCentredOn({ lat: 0, lon: 0 }, 1), 700, 1200, 0.25, 10, 10);
    expect(out.zoom).toBe(1);
    const inn = zoomViewAt(viewCentredOn({ lat: 0, lon: 0 }, 20), W, H, 100, 10, 10);
    expect(inn.zoom).toBe(MAX_ZOOM);
  });
});
