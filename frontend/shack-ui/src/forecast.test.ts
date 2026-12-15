import { describe, expect, it } from "vitest";
import {
  bandsHeardBetween,
  chanceWords,
  compareWithReports,
  currentIonosondes,
  contours,
  fieldStrength,
  FORECAST_BANDS,
  gridAt,
  MUF_LEVELS,
  GREYLINE_MIN_RISE,
  upcomingWindows,
  utcHhmm,
  windowCause,
  windowHours,
  windowOpen,
  windowText,
  type GreylineWindow,
  type Grid,
  type PropPath,
} from "./index";

/** A small world: 3 rows of latitude by 4 columns of longitude (90° apart). */
function grid(values: number[]): Grid {
  return { lat0: -30, lon0: -135, dlat: 30, dlon: 90, rows: 3, cols: 4, values };
}

describe("world grids", () => {
  const g = grid([1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12]);

  it("look a place up in its cell, wrapping in longitude", () => {
    expect(gridAt(g, -30, -135)).toBe(1);
    expect(gridAt(g, 2, -40)).toBe(6);
    expect(gridAt(g, 30, 135)).toBe(12);
    expect(gridAt(g, 30, 135 - 360)).toBe(12);
    expect(gridAt(g, 89, 0)).toBeNull();
  });

  it("draw a contour between cells on either side of a level", () => {
    // Low in the south row, high above: the 5.5 line runs west to east between rows 0 and 1.
    const [c] = contours(grid([1, 1, 1, 1, 10, 10, 10, 10, 10, 10, 10, 10]), [5.5]);
    expect(c?.segments).toHaveLength(4); // one per column, wrapping round
    for (const [[, y1], [, y2]] of c?.segments ?? []) {
      expect(y1).toBeCloseTo(-30 + 30 * (4.5 / 9));
      expect(y2).toBeCloseTo(y1);
    }
    // A level nowhere reached draws nothing.
    expect(contours(g, [100])[0]?.segments).toHaveLength(0);
  });

  it("set the MUF lines at band edges, and strength by value", () => {
    expect(MUF_LEVELS.map((l) => l.band)).toEqual(["40m", "30m", "20m", "17m", "15m", "12m", "10m"]);
    expect(fieldStrength("coverage", 5)).toBe(0);
    expect(fieldStrength("coverage", 10)).toBeCloseTo(0.15);
    expect(fieldStrength("coverage", 100)).toBe(1);
    expect(fieldStrength("absorption", 0)).toBe(0);
    expect(fieldStrength("absorption", 10)).toBeGreaterThan(fieldStrength("absorption", 5));
    expect(FORECAST_BANDS).not.toContain("2m");
    expect(chanceWords(95)).toBe("very likely");
    expect(chanceWords(3)).toBe("unlikely");
  });
});

describe("the forecast against live reports", () => {
  const end = (call: string, lat: number, lon: number) => ({ call, lat, lon, grid: null }) as unknown as PropPath["tx"];
  const path = (band: string, tx: PropPath["tx"], rx: PropPath["rx"]) =>
    ({ band, tx, rx, mode: "FT8", source: "pskreporter", snr: -10, age: 60, count: 1, qso: false }) as PropPath;
  const home = { lat: -41.3, lon: 173.3 };
  // Open (80 %) everywhere north of the equator, closed (5 %) south of it.
  const coverage = grid([5, 5, 5, 5, 80, 80, 80, 80, 80, 80, 80, 80]);

  it("counts reports from near home that land where the band was forecast open", () => {
    const paths = [
      path("20m", end("ZL2AB", -41.0, 174.0), end("JA1XYZ", 35.7, 139.7)), // near → open
      path("20m", end("W6ABC", 34.0, -118.0), end("ZL1CD", -36.8, 174.8)), // heard near home → open
      path("20m", end("ZL3EF", -43.5, 172.6), end("VK6GH", -31.9, 115.9)), // near → closed area
      path("20m", end("ZL2AB", -41.0, 174.0), end("JA1XYZ", 35.6, 139.6)), // same far square
      path("20m", end("ZL2AB", -41.0, 174.0), end("ZL4IJ", -45.9, 170.5)), // too close to count
      path("20m", end("G4ABC", 51.5, 0.0), end("JA1XYZ", 35.7, 139.7)), // not near home
      path("40m", end("ZL2AB", -41.0, 174.0), end("JA1XYZ", 35.7, 139.7)), // other band
    ];
    const c = compareWithReports(coverage, paths, home, "20m");
    expect(c.checks.map((x) => x.call)).toEqual(["JA1XYZ", "W6ABC", "VK6GH"]);
    expect(c.checks.map((x) => x.agreed)).toEqual([true, true, false]);
    expect(c.agreed).toBe(2);
    expect(c.share).toBeCloseTo(2 / 3);
    expect(compareWithReports(coverage, [], home, "20m").share).toBeNull();
  });

  it("finds the bands a path is heard on now, either way round", () => {
    const paths = [
      path("20m", end("ZL2AB", -41.0, 174.0), end("G4ABC", 51.0, 0.5)),
      path("40m", end("M0XYZ", 52.0, -1.0), end("ZL3EF", -43.5, 172.6)),
      path("15m", end("ZL2AB", -41.0, 174.0), end("JA1XYZ", 35.7, 139.7)),
    ];
    const heard = bandsHeardBetween(paths, home, { lat: 51.5, lon: -0.1 });
    expect([...heard].sort()).toEqual(["20m", "40m"]);
  });
});

describe("currentIonosondes", () => {
  it("keeps only readings from the last 90 minutes", () => {
    const now = Date.parse("2026-12-07T05:00:00Z");
    const stations = [
      { code: "NOW", time: "2026-12-07T04:50:00" },
      { code: "HOUR", time: "2026-12-07T04:00:00Z" },
      { code: "OLD", time: "2026-12-07T03:00:00" },
      { code: "YEARS", time: "2019-03-14T12:00:00" },
      { code: "FUTURE", time: "2026-12-08T05:00:00" },
      { code: "BAD", time: "not a time" },
    ];
    expect(currentIonosondes(stations, now).map((s) => s.code)).toEqual(["NOW", "HOUR"]);
  });
});

describe("greyline windows", () => {
  const w = (over: Partial<GreylineWindow> = {}): GreylineWindow => ({
    band: "80m",
    start: "2026-12-07T16:37:00Z",
    peak: "2026-12-07T16:53:00Z",
    end: "2026-12-07T17:07:00Z",
    gain_db: 7.6,
    at: "from",
    event: "sunrise",
    both_ends: false,
    reliability: 98,
    reliability_without: 82,
    ...over,
  });
  const at = (hhmm: string) => Date.parse(`2026-12-07T${hhmm}:00Z`);

  it("read as one line, naming whose sunrise or sunset", () => {
    expect(windowText(w())).toBe("80m 16:37–17:07 UTC, your sunrise, +7.6 dB, 82% to 98%");
    expect(windowCause(w({ at: "to", event: "sunset" }), "VK3DCL")).toBe("VK3DCL's sunset");
    expect(windowCause(w({ at: "to", event: "sunset" }))).toBe("their sunset");
    expect(windowCause(w({ both_ends: true }))).toBe("your sunrise, both ends on the greyline");
    expect(utcHhmm("2026-12-07T09:05:00")).toBe("09:05");
  });

  it("drop the closed ones and put the soonest first", () => {
    const later = w({ band: "40m", start: "2026-12-07T16:47:00Z", end: "2026-12-07T17:49:00Z" });
    const earlier = w({ band: "160m", start: "2026-12-07T09:21:00Z", end: "2026-12-07T09:37:00Z" });
    expect(upcomingWindows([later, w(), earlier], at("12:00")).map((x) => x.band)).toEqual(["80m", "40m"]);
    expect(upcomingWindows([later, w(), earlier], at("09:00")).map((x) => x.band)).toEqual(["160m", "80m", "40m"]);
    // A window on a band open (or shut) whatever happens isn't worth showing.
    const flat = w({ band: "20m", reliability: 99, reliability_without: 99 - GREYLINE_MIN_RISE + 1 });
    expect(upcomingWindows([flat, w()], at("12:00")).map((x) => x.band)).toEqual(["80m"]);
    expect(windowOpen(w(), at("16:50"))).toBe(true);
    expect(windowOpen(w(), at("16:30"))).toBe(false);
    expect(windowOpen(w(), at("17:30"))).toBe(false);
  });

  it("mark the hours they touch on the day chart", () => {
    const day = Date.parse("2026-12-07T00:00:00Z");
    expect(windowHours(w(), day)).toEqual([16, 17]);
    expect(windowHours(w({ start: "2026-12-07T09:21:00Z", end: "2026-12-07T09:37:00Z" }), day)).toEqual([9]);
    // A window of the next day isn't on this day's chart.
    expect(windowHours(w({ start: "2026-12-08T01:00:00Z", end: "2026-12-08T01:30:00Z" }), day)).toEqual([]);
  });
});

describe("band detail", () => {
  it("gives both signals when they differ, and the way round when it isn't short", async () => {
    const { bandDetail, pathTag } = await import("./forecast");
    expect(bandDetail({ snr: 4, snr_out: 4, snr_in: 4, path: "short", beam: 338 })).toBe(", +4 dB");
    expect(bandDetail({ snr: -9, snr_out: -9, snr_in: 4 })).toBe(", you there -9 dB, them here +4 dB");
    expect(bandDetail({ snr: 2, path: "long", beam: 158 })).toBe(", +2 dB; long path, beam 158°");
    expect(bandDetail({})).toBe("");
    expect(pathTag({ path: "skew" })).toBe("Skew");
    expect(pathTag({ path: "short" })).toBe("");
  });
});
