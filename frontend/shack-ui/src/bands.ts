/** Amateur bands as `[ADIF band name, lower edge MHz, upper edge MHz]`. Edges are generous
 *  so one table serves every ITU region; it's for suggesting a band, not for licensing. */
const BANDS: ReadonlyArray<readonly [string, number, number]> = [
  ["2190m", 0.1357, 0.1378],
  ["630m", 0.472, 0.479],
  ["160m", 1.8, 2.0],
  ["80m", 3.5, 4.0],
  ["60m", 5.06, 5.45],
  ["40m", 7.0, 7.3],
  ["30m", 10.1, 10.15],
  ["20m", 14.0, 14.35],
  ["17m", 18.068, 18.168],
  ["15m", 21.0, 21.45],
  ["12m", 24.89, 24.99],
  ["10m", 28.0, 29.7],
  ["6m", 50.0, 54.0],
  ["4m", 70.0, 70.5],
  ["2m", 144.0, 148.0],
  ["1.25m", 222.0, 225.0],
  ["70cm", 420.0, 450.0],
  ["33cm", 902.0, 928.0],
  ["23cm", 1240.0, 1300.0],
  ["13cm", 2300.0, 2450.0],
  ["9cm", 3300.0, 3500.0],
  ["6cm", 5650.0, 5925.0],
  ["3cm", 10000.0, 10500.0],
];

/** Bands offered in the entry form's band list. */
export const COMMON_BANDS: readonly string[] = [
  "160m", "80m", "60m", "40m", "30m", "20m", "17m", "15m", "12m", "10m",
  "6m", "4m", "2m", "70cm", "23cm",
];

/** The band containing a frequency in MHz, or `null` if it isn't in an amateur band. */
export function bandForFreq(mhz: number): string | null {
  if (!Number.isFinite(mhz)) return null;
  return BANDS.find(([, lo, hi]) => mhz >= lo && mhz <= hi)?.[0] ?? null;
}
