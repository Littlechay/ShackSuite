// The named lines of latitude drawn on the map: the equator, the tropics and the polar
// circles. The tropics and polar circles follow the tilt of the Earth's axis (the obliquity of
// the ecliptic), which shrinks by about half a second of arc a year, so they are worked out
// for the date rather than fixed.

/** One named line of latitude. */
export interface NamedParallel {
  id: "arctic" | "cancer" | "equator" | "capricorn" | "antarctic";
  name: string;
  /** Degrees, north positive. */
  lat: number;
}

/** The obliquity of the ecliptic (the tilt of the Earth's axis), in degrees, for a date. The
 *  IAU 2006 formula's first two terms: good to well under a second of arc for centuries
 *  either side of 2000. */
export function obliquity(when: Date): number {
  // Julian centuries since J2000.0 (2000-01-01 12:00 TT; UTC is close enough here).
  const t = (when.getTime() / 86_400_000 + 2440587.5 - 2451545.0) / 36525;
  return 23.439279444 - (46.815 / 3600) * t;
}

/** The equator, tropics and polar circles for a date, north to south. */
export function namedParallels(when: Date): NamedParallel[] {
  const tilt = obliquity(when);
  return [
    { id: "arctic", name: "Arctic Circle", lat: 90 - tilt },
    { id: "cancer", name: "Tropic of Cancer", lat: tilt },
    { id: "equator", name: "Equator", lat: 0 },
    { id: "capricorn", name: "Tropic of Capricorn", lat: -tilt },
    { id: "antarctic", name: "Antarctic Circle", lat: -(90 - tilt) },
  ];
}

/** A latitude in degrees and minutes: `23°26′N`, `66°34′S`, `0°`. */
export function formatLatitudeDM(lat: number): string {
  const totalMinutes = Math.round(Math.abs(lat) * 60);
  if (totalMinutes === 0) return "0°";
  const degrees = Math.floor(totalMinutes / 60);
  const minutes = totalMinutes % 60;
  const hemisphere = lat < 0 ? "S" : "N";
  return minutes === 0 ? `${degrees}°${hemisphere}` : `${degrees}°${String(minutes).padStart(2, "0")}′${hemisphere}`;
}
