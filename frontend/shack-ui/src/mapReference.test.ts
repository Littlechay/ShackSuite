import { describe, expect, it } from "vitest";
import {
  DATE_LINE,
  densify,
  formatEdgeDegrees,
  graticuleStep,
  greatCircle,
  ituRegionOf,
} from "./index";

describe("map reference lines", () => {
  it("runs the date line from pole to pole, continuously", () => {
    expect(DATE_LINE[0]).toEqual([180, 90]);
    expect(DATE_LINE.at(-1)).toEqual([180, -90]);
    for (let i = 1; i < DATE_LINE.length; i++) {
      expect(Math.abs(DATE_LINE[i]![0] - DATE_LINE[i - 1]![0])).toBeLessThan(25);
      expect(DATE_LINE[i]![1]).toBeLessThanOrEqual(DATE_LINE[i - 1]![1] + 8) // north round the Line Islands;
    }
    // East round Kiribati's Line Islands to 150°W
    expect(Math.max(...DATE_LINE.map(([lon]) => lon))).toBeCloseTo(210, 0);
  });

  it("adds points along each segment", () => {
    const line = densify([[0, 0], [10, 0], [10, -3]], 1);
    expect(line.length).toBe(14);
    expect(line[5]).toEqual([5, 0]);
    expect(line.at(-1)).toEqual([10, -3]);
  });

  it("follows great circles across 180°", () => {
    const arc = greatCircle([165, 50], [190, 10], 10);
    expect(arc[0]![0]).toBeCloseTo(165, 6);
    expect(arc.at(-1)![0]).toBeCloseTo(190, 6);
    expect(arc.at(-1)![1]).toBeCloseTo(10, 6);
    for (let i = 1; i < arc.length; i++) expect(arc[i]![0]).toBeGreaterThan(arc[i - 1]![0]);
  });

  it("places entities in their ITU and IARU regions", () => {
    const cases: [string, number, number, string | undefined, number][] = [
      ["England", 52, -1, "G", 1],
      ["Iceland", 65, -19, "TF", 1],
      ["Azores", 38.7, -27.2, "CU", 1],
      ["Ascension", -7.9, -14.4, "ZD8", 1],
      ["Oman", 23.6, 58.6, "A4", 1],
      ["Iraq", 33, 43, "YI", 1],
      ["Asiatic Russia, by rule", 55.9, 84.1, "UA9", 1],
      ["Mongolia, by rule", 46.8, 102.2, "JT", 1],
      ["Greenland", 74, -42.8, "OX", 2],
      ["Fernando de Noronha", -3.9, -32.4, "PY0F", 2],
      ["Hawaii", 21.1, -157.5, "KH6", 2],
      ["Easter Island", -27.1, -109.4, "CE0Y", 2],
      ["Alaska", 61.4, -148.9, "KL", 2],
      ["Iran, by rule", 32, 53, "EP", 3],
      ["Pakistan", 30, 70, "AP", 3],
      ["Japan", 36, 138, "JA", 3],
      ["New Zealand", -41.3, 173.3, "ZL", 3],
      ["Eastern Kiribati", 1.8, -157.4, "T32", 3],
      ["Samoa", -13.8, -172, "5W", 3],
    ];
    for (const [name, lat, lon, prefix, region] of cases) {
      expect([name, ituRegionOf(lat, lon, prefix)]).toEqual([name, region]);
    }
  });

  it("spaces latitude and longitude figures for the zoom", () => {
    expect(graticuleStep(3.5)).toBe(30); // the whole world on a laptop
    expect(graticuleStep(10)).toBe(10);
    expect(graticuleStep(80)).toBe(1);
    expect(graticuleStep(1000)).toBe(0.25);
  });

  it("writes the figures", () => {
    expect(formatEdgeDegrees(30, "lat")).toBe("30°N");
    expect(formatEdgeDegrees(-15, "lat")).toBe("15°S");
    expect(formatEdgeDegrees(0, "lon")).toBe("0°");
    expect(formatEdgeDegrees(180, "lon")).toBe("180°");
    expect(formatEdgeDegrees(-180, "lon")).toBe("180°");
    expect(formatEdgeDegrees(200, "lon")).toBe("160°W");
    expect(formatEdgeDegrees(172.5, "lon")).toBe("172°30′E");
  });
});
