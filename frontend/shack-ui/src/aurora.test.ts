import { describe, expect, it } from "vitest";
import { auroraAt, type AuroraMap } from "./index";

const forecast = (cells: number[][]): AuroraMap => ({ cells, north_max: 0, south_max: 0 });

describe("aurora", () => {
  it("gives the chance at a place, by the nearest cell", () => {
    const map = forecast([
      [-180, 66, 25],
      [12, -70, 40],
    ]);
    expect(auroraAt(map, 66.2, 179.6)).toBe(25);
    expect(auroraAt(map, 66.2, -179.6)).toBe(25);
    expect(auroraAt(map, -69.8, 11.7)).toBe(40);
    expect(auroraAt(map, 0, 0)).toBe(0);
  });
});
