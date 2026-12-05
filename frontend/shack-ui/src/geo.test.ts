import { describe, expect, it } from "vitest";
import {
  antipode,
  placeStation,
  lonOverlap,
  boundsMeet,
  bearingDeg,
  destination,
  distanceKm,
  formatLatLon,
  formatLongitude,
  isLocator,
  latLonToLocator,
  locatorBounds,
  locatorToLatLon,
  normaliseLon,
  pathBetween,
  subsolarPoint,
  sunElevation,
} from "./geo";

const nelson = { lat: -41.27, lon: 173.28 };
const london = { lat: 51.5074, lon: -0.1278 };

describe("longitudes", () => {
  it("wrap into -180..180", () => {
    expect(normaliseLon(190)).toBe(-170);
    expect(normaliseLon(-190)).toBe(170);
    expect(normaliseLon(540)).toBe(-180);
    expect(normaliseLon(0)).toBe(0);
    expect(normaliseLon(-360)).toBe(0);
    expect(normaliseLon(173.28)).toBeCloseTo(173.28, 9);
  });

  it("format compactly", () => {
    expect(formatLongitude(173.4)).toBe("173°E");
    expect(formatLongitude(-120)).toBe("120°W");
    expect(formatLongitude(0.2)).toBe("0°");
    expect(formatLongitude(180)).toBe("180°");
    expect(formatLatLon(nelson)).toBe("41.27°S 173.28°E");
  });
});

describe("Maidenhead locators", () => {
  it("recognise 2, 4, 6 and 8 characters in any case", () => {
    for (const ok of ["RF", "RF73", "RF73lr", "rf73LR", "RF73lr12", "AA00aa00", "RR99xx99"]) {
      expect(isLocator(ok), ok).toBe(true);
    }
    for (const bad of ["", "R", "RF7", "SF73", "RF73yz", "RF73lr1", "RF73lr12ab"]) {
      expect(isLocator(bad), bad).toBe(false);
    }
    expect(isLocator(" IO91wm "), "surrounding space is ignored").toBe(true);
  });

  it("give the centre of the cell", () => {
    const io91 = locatorToLatLon("IO91")!;
    expect(io91.lat).toBeCloseTo(51.5, 9);
    expect(io91.lon).toBeCloseTo(-1, 9);
    const re68 = locatorToLatLon("RE68")!;
    expect(re68.lat).toBeCloseTo(-41.5, 9);
    expect(re68.lon).toBeCloseTo(173, 9);
    const re68hr = locatorToLatLon("re68HR")!;
    expect(re68hr.lat).toBeCloseTo(-42 + 17.5 / 24, 9);
    expect(re68hr.lon).toBeCloseTo(172 + 7.5 / 12, 9);
    expect(locatorToLatLon("nope")).toBeNull();
  });

  it("give the bounds of the cell", () => {
    expect(locatorBounds("JJ")).toEqual({ south: 0, west: 0, height: 10, width: 20 });
    const b = locatorBounds("FN31pr")!;
    expect(b.width).toBeCloseTo(2 / 24, 12);
    expect(b.height).toBeCloseTo(1 / 24, 12);
  });

  it("round-trip from a point", () => {
    expect(latLonToLocator(london.lat, london.lon, 6)).toBe("IO91wm");
    expect(latLonToLocator(nelson.lat, nelson.lon, 4)).toBe("RE68");
    expect(latLonToLocator(-42 + 17.5 / 24, 172 + 7.5 / 12, 6)).toBe("RE68hr");
    expect(latLonToLocator(41.714775, -72.727260, 8)).toBe("FN31pr21");
    expect(latLonToLocator(51.5, -1, 4)).toBe("IO91");
    expect(latLonToLocator(51.5, -1, 2)).toBe("IO");
  });

  it("keep the poles and the antimeridian on the grid", () => {
    expect(latLonToLocator(90, 180, 6)).toBe("AR09ax");
    expect(latLonToLocator(-90, -180, 6)).toBe("AA00aa");
    expect(latLonToLocator(0, 179.99, 4)).toBe("RJ90");
  });
});

describe("great circles", () => {
  it("measure distance", () => {
    expect(distanceKm(london, london)).toBe(0);
    // London to Nelson, about 18,700 km: almost antipodal.
    expect(distanceKm(london, nelson)).toBeGreaterThan(18_500);
    expect(distanceKm(london, nelson)).toBeLessThan(18_900);
    // A quarter of the way round the equator.
    expect(distanceKm({ lat: 0, lon: 0 }, { lat: 0, lon: 90 })).toBeCloseTo(10_007.5, 0);
  });

  it("give the beam heading", () => {
    expect(bearingDeg({ lat: 0, lon: 0 }, { lat: 10, lon: 0 })).toBeCloseTo(0, 9);
    expect(bearingDeg({ lat: 0, lon: 0 }, { lat: 0, lon: 10 })).toBeCloseTo(90, 9);
    expect(bearingDeg({ lat: 0, lon: 0 }, { lat: -10, lon: 0 })).toBeCloseTo(180, 9);
    expect(bearingDeg({ lat: 0, lon: 0 }, { lat: 0, lon: -10 })).toBeCloseTo(270, 9);
    // Crossing the antimeridian takes the short way.
    expect(bearingDeg({ lat: 0, lon: 179 }, { lat: 0, lon: -179 })).toBeCloseTo(90, 6);
  });

  it("give long path as the rest of the circle", () => {
    const p = pathBetween(nelson, london);
    expect(p.shortKm + p.longKm).toBeCloseTo(2 * Math.PI * 6371.0088, 6);
    expect(p.longBearing).toBeCloseTo((p.shortBearing + 180) % 360, 9);
  });

  it("find the point along a bearing", () => {
    const north = destination({ lat: 0, lon: 0 }, 0, 10_007.5);
    expect(north.lat).toBeCloseTo(90, 1);
    const east = destination({ lat: 0, lon: 170 }, 90, distanceKm({ lat: 0, lon: 0 }, { lat: 0, lon: 20 }));
    expect(east.lat).toBeCloseTo(0, 9);
    expect(east.lon).toBeCloseTo(-170, 9);
    // Travelling there and measuring back agree.
    const p = destination(nelson, 300, 5000);
    expect(distanceKm(nelson, p)).toBeCloseTo(5000, 6);
    expect(bearingDeg(nelson, p)).toBeCloseTo(300, 6);
  });

  it("find the antipode", () => {
    expect(antipode({ lat: 10, lon: 170 })).toEqual({ lat: -10, lon: -10 });
  });
});

describe("the sun", () => {
  it("is over the equator at the March equinox", () => {
    const sun = subsolarPoint(new Date("2024-03-20T03:06:00Z"));
    expect(Math.abs(sun.lat)).toBeLessThan(0.05);
  });

  it("is over the tropics at the solstices", () => {
    expect(subsolarPoint(new Date("2024-06-20T20:51:00Z")).lat).toBeCloseTo(23.44, 1);
    expect(subsolarPoint(new Date("2024-12-21T09:20:00Z")).lat).toBeCloseTo(-23.44, 1);
  });

  it("is near Greenwich at noon UTC, off by the equation of time", () => {
    // Early November the sun runs about 16 minutes fast: it crossed Greenwich at 11:44,
    // so by 12:00 it is about 4° west.
    const nov = subsolarPoint(new Date("2024-11-03T12:00:00Z"));
    expect(nov.lon).toBeLessThan(-3.7);
    expect(nov.lon).toBeGreaterThan(-4.4);
    // Mid-February it runs about 14 minutes slow, so it is still about 3.5° east.
    const feb = subsolarPoint(new Date("2024-02-11T12:00:00Z"));
    expect(feb.lon).toBeGreaterThan(3.2);
    expect(feb.lon).toBeLessThan(3.8);
  });

  it("moves west 15° an hour", () => {
    const a = subsolarPoint(new Date("2025-01-01T00:00:00Z"));
    const b = subsolarPoint(new Date("2025-01-01T01:00:00Z"));
    expect(normaliseLon(a.lon - b.lon)).toBeCloseTo(15, 0);
  });

  it("is up at midday and down at midnight", () => {
    // Nelson in December: local noon is about 00:30 UTC.
    expect(sunElevation(nelson, new Date("2025-12-21T00:30:00Z"))).toBeGreaterThan(65);
    expect(sunElevation(nelson, new Date("2025-12-21T12:30:00Z"))).toBeLessThan(-20);
  });
});

describe("boundsMeet", () => {
  it("tests a box against the view, across the antimeridian too", () => {
    const japan: [number, number, number, number] = [122, 24, 154, 46];
    expect(boundsMeet(japan, 100, 0, 160, 60)).toBe(true);
    expect(boundsMeet(japan, -20, 30, 40, 70)).toBe(false);
    // A view centred on the Pacific, unwrapped east of 180°
    expect(boundsMeet(japan, 150, -50, 250, 50)).toBe(true);
    // A box that itself crosses 180° (Fiji, say), seen from either side
    const fiji: [number, number, number, number] = [177, -21, -178, -12];
    expect(boundsMeet(fiji, 170, -30, 190, 0)).toBe(true);
    expect(boundsMeet(fiji, -190, -30, -170, 0)).toBe(true);
    expect(boundsMeet(fiji, 0, -30, 100, 0)).toBe(false);
    // Out by latitude
    expect(boundsMeet(fiji, 170, 10, 190, 40)).toBe(false);
    // The whole world in view
    expect(boundsMeet(japan, -400, -80, 400, 80)).toBe(true);
  });
});

describe("placeStation", () => {
  it("prefers what the station sent, then a locator, then its country", () => {
    const heard = { lat: 1, lon: 2, source: "grid" as const };
    expect(placeStation({ heard, grid: "RE78", entity: { lat: 9, lon: 9 } })).toEqual({ lat: 1, lon: 2, by: "grid" });
    const country = { lat: 5, lon: 6, source: "dxcc" as const };
    expect(placeStation({ heard: country, grid: "RE78" })?.by).toBe("grid");
    expect(placeStation({ heard: country, grid: "" })).toEqual({ lat: 5, lon: 6, by: "dxcc" });
    expect(placeStation({ grid: "nonsense", entity: { lat: 9, lon: 8 } })).toEqual({ lat: 9, lon: 8, by: "dxcc" });
    expect(placeStation({})).toBeNull();
  });
});

describe("lonOverlap", () => {
  it("handles spans across the date line", () => {
    expect(lonOverlap(170, 175, 172, 180)).toBe(true);
    expect(lonOverlap(170, 175, 176, 180)).toBe(false);
    expect(lonOverlap(178, -178, 179, 185)).toBe(true); // a piece across the line, a view past 180
    expect(lonOverlap(-10, 10, 170, 190)).toBe(false);
    expect(lonOverlap(-179, -170, 170, 190)).toBe(true);
    expect(lonOverlap(0, 5, -180, 180)).toBe(true);
  });
});
