import { describe, expect, it } from "vitest";
import { ageWeight, heatAt, pathHeat, pathIntensity, PROP_BANDS, seasonHeat, seasonIntensity, snrWeight, sunLine, sunParts } from "./propagation";

describe("propagation", () => {
  it("lists the bands long to short", () => {
    expect(PROP_BANDS[0]).toBe("160m");
    expect(PROP_BANDS.indexOf("40m")).toBeLessThan(PROP_BANDS.indexOf("20m"));
    expect(PROP_BANDS.at(-1)).toBe("2m");
  });

  it("weighs strength and age", () => {
    expect(snrWeight(-30)).toBeCloseTo(0.2);
    expect(snrWeight(20)).toBe(1);
    expect(snrWeight(null)).toBeCloseTo(0.55);
    expect(snrWeight(0)).toBeGreaterThan(snrWeight(-10));
    expect(ageWeight(0, 30)).toBe(1);
    expect(ageWeight(900, 30)).toBeCloseTo(0.5);
    expect(ageWeight(5000, 30)).toBe(0);
    expect(pathIntensity(15, 0, 30)).toBe(1);
    expect(pathIntensity(15, 900, 30)).toBeCloseTo(0.5);
  });

  it("counts busy squares and many years for more, up to a limit", () => {
    expect(seasonIntensity(1, 1)).toBeLessThan(seasonIntensity(10, 1));
    expect(seasonIntensity(10, 1)).toBeLessThan(seasonIntensity(10, 4));
    expect(seasonIntensity(1000, 10)).toBeLessThanOrEqual(1);
  });

  it("writes the sun indices on one line and flags storms and flares", () => {
    const s = { sfi: 127.4, ssn: 96, a: 13, k: 3.33, xray: "B5.5" };
    expect(sunLine(s)).toBe("SFI 127 · SSN 96 · A 13 · K 3.3 · X-ray B5.5");
    expect(sunParts(s).some((p) => p.warn)).toBe(false);
    const storm = sunParts({ k: 5, a: 40, xray: "M1.2" });
    expect(storm.map((p) => [p.label, p.value, p.warn])).toEqual([
      ["A", "40", true],
      ["K", "5", true],
      ["X-ray", "M1.2", true],
    ]);
    expect(sunLine(null)).toBe("");
  });
});

describe("heat", () => {
  const at = (lat: number, lon: number) => ({ lat, lon });
  it("puts heat at both ends, merges nearby reports and links fresh ones", () => {
    const heat = pathHeat(
      [
        { band: "20m", tx: at(51.5, -0.1), rx: at(40.7, -74), snr: 0, age: 30 },
        { band: "20m", tx: at(51.52, -0.12), rx: at(35.7, 139.7), snr: 10, age: 600 },
        { band: "40m", tx: at(51.5, -0.1), rx: at(-36.8, 174.7), snr: -20, age: 1200, qso: true },
      ],
      30,
    );
    const london20 = heat.cells.filter((c) => c.band === "20m" && Math.abs(c.lat - 51.5) < 0.1);
    expect(london20).toHaveLength(1);
    expect(london20[0]!.count).toBe(2);
    expect(london20[0]!.best).toBe(10);
    expect(london20[0]!.weight).toBeLessThanOrEqual(1);
    expect(heat.cells).toHaveLength(5);
    // The first is fresh, the second too old for a link, the third a QSO.
    expect(heat.links.map((l) => [l.band, l.qso])).toEqual([
      ["20m", false],
      ["40m", true],
    ]);
  });

  it("weighs the log's squares and links them from home when few", () => {
    const heat = seasonHeat([{ band: "15m", lat: 10, lon: 20, qsos: 6, years: 3 }], at(-41, 173));
    expect(heat.cells[0]!.count).toBe(6);
    expect(heat.links).toHaveLength(1);
    expect(seasonHeat([{ band: "15m", lat: 10, lon: 20, qsos: 6, years: 3 }], null).links).toHaveLength(0);
  });

  it("sums the cells near a place by band, long to short", () => {
    expect(
      heatAt([
        { band: "20m", lat: 0, lon: 0, weight: 1, count: 2, best: -5 },
        { band: "40m", lat: 0, lon: 0, weight: 1, count: 1, best: null },
        { band: "20m", lat: 0, lon: 1, weight: 1, count: 3, best: 4 },
      ]),
    ).toEqual([
      { band: "40m", count: 1, best: null },
      { band: "20m", count: 5, best: 4 },
    ]);
  });
});
