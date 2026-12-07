import { describe, expect, it } from "vitest";
import {
  AZ_MARGIN,
  HALF_CIRCUMFERENCE_KM,
  atBearing,
  azRingKm,
  azRingRadius,
  azRingsKm,
  azScale,
  bearingOf,
  clampAzZoom,
  compassPoint,
} from "./index";

describe("azimuthal map", () => {
  it("fits the whole world inside the bearing ring at zoom 1", () => {
    expect(azRingRadius(1000, 600)).toBe(300 - AZ_MARGIN);
    // The antipode (π radians away) lands on the ring.
    expect(azScale(1, 1000, 600) * Math.PI).toBeCloseTo(270);
    expect(azScale(4, 1000, 600) * Math.PI).toBeCloseTo(1080);
    expect(azRingKm(1)).toBeCloseTo(HALF_CIRCUMFERENCE_KM);
    expect(azRingKm(10)).toBeCloseTo(HALF_CIRCUMFERENCE_KM / 10);
  });

  it("keeps the zoom in range", () => {
    expect(clampAzZoom(0.2)).toBe(1);
    expect(clampAzZoom(500)).toBe(80);
    expect(clampAzZoom(Number.NaN)).toBe(1);
  });

  it("puts rings at round distances, a handful at a time", () => {
    expect(azRingsKm(1)).toEqual([2500, 5000, 7500, 10000, 12500, 15000, 17500]);
    expect(azRingsKm(4)).toEqual([1000, 2000, 3000, 4000]);
    const close = azRingsKm(40);
    expect(close[0]).toBe(100);
    expect(close.length).toBeGreaterThanOrEqual(3);
    expect(close.length).toBeLessThanOrEqual(8);
  });

  it("turns bearings into screen positions and back, north up", () => {
    const [x, y] = atBearing(100, 100, 90, 50);
    expect([x, y].map((v) => Math.round(v))).toEqual([150, 100]);
    expect(atBearing(100, 100, 0, 50).map(Math.round)).toEqual([100, 50]);
    expect(bearingOf(100, 100, 100, 150)).toBeCloseTo(180);
    expect(bearingOf(100, 100, 50, 100)).toBeCloseTo(270);
    expect(compassPoint(90)).toBe("E");
    expect(compassPoint(45)).toBeNull();
  });
});
