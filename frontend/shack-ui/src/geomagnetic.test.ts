import { describe, expect, it } from "vitest";
import { dipEquator, fieldDownNt } from "./index";

const when = new Date("2026-12-17T00:00:00Z");
const latAt = (lon: number) => dipEquator(when, 1).find(([l]) => l === lon)?.[1];

describe("geomagnetic", () => {
  it("gives the field's strength and direction", () => {
    // About 50,000 nT straight down in mid-latitude Europe, about 50,000 nT straight up in
    // New Zealand (the field points up out of the ground in the south).
    expect(fieldDownNt(50, 10, when)).toBeGreaterThan(40_000);
    expect(fieldDownNt(50, 10, when)).toBeLessThan(50_000);
    expect(fieldDownNt(-41.3, 173.3, when)).toBeLessThan(-45_000);
  });

  it("puts the dip equator where an independent IGRF-14 implementation does", () => {
    // Reference values from ppigrf (K. Laundal) for the same date, at sea level: within 0.3°.
    const reference: [number, number][] = [
      [-140, -2.85],
      [-100, -8.47],
      [-75, -10.91], // Huancayo, Peru, built on the dip equator in 1922, is now a degree south of it
      [-40, 6.81],
      [0, 11.9],
      [77, 6.92], // Southern India: Thiruvananthapuram (8.5°N) is now north of it
      [140, 7.83],
    ];
    for (const [lon, lat] of reference) expect(Math.abs(latAt(lon)! - lat)).toBeLessThan(0.3);
  });

  it("runs all the way round", () => {
    const line = dipEquator(when);
    expect(line.length).toBe(181);
    expect(line[0]![0]).toBe(-180);
    expect(line.at(-1)![0]).toBe(180);
    expect(line[0]![1]).toBeCloseTo(line.at(-1)![1], 6);
  });
});
