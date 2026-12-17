import { describe, expect, it } from "vitest";
import { formatLatitudeDM, namedParallels, obliquity } from "./index";

describe("parallels", () => {
  it("gives the tilt of the Earth's axis for a date", () => {
    // 23°26′21.4″ at J2000.0
    expect(obliquity(new Date("2000-01-01T12:00:00Z"))).toBeCloseTo(23.43928, 4);
    // About 47″ less a century later
    expect(obliquity(new Date("2100-01-01T12:00:00Z"))).toBeCloseTo(23.42627, 3);
    expect(obliquity(new Date("2026-12-17T00:00:00Z"))).toBeCloseTo(23.4358, 3);
  });

  it("puts the tropics at the tilt and the polar circles at its complement", () => {
    const when = new Date("2026-06-21T00:00:00Z");
    const tilt = obliquity(when);
    const byId = Object.fromEntries(namedParallels(when).map((p) => [p.id, p.lat]));
    expect(byId.equator).toBe(0);
    expect(byId.cancer).toBeCloseTo(tilt, 10);
    expect(byId.capricorn).toBeCloseTo(-tilt, 10);
    expect(byId.arctic).toBeCloseTo(90 - tilt, 10);
    expect(byId.antarctic).toBeCloseTo(tilt - 90, 10);
    expect(namedParallels(when).map((p) => p.id)).toEqual(["arctic", "cancer", "equator", "capricorn", "antarctic"]);
  });

  it("writes latitudes in degrees and minutes", () => {
    expect(formatLatitudeDM(23.4359)).toBe("23°26′N");
    expect(formatLatitudeDM(-66.5641)).toBe("66°34′S");
    expect(formatLatitudeDM(0)).toBe("0°");
    expect(formatLatitudeDM(-10)).toBe("10°S");
    expect(formatLatitudeDM(45.999)).toBe("46°N");
  });
});
