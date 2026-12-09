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

/** Every band above, long wavelength first. */
export const ALL_BANDS: readonly string[] = BANDS.map(([band]) => band);

/** LF, MF and HF: every band up to 10 m. */
export const HF_BANDS: readonly string[] = ALL_BANDS.slice(0, ALL_BANDS.indexOf("10m") + 1);

/** VHF and up: 6 m and every band above it. */
export const VHF_BANDS: readonly string[] = ALL_BANDS.slice(ALL_BANDS.indexOf("6m"));

const bandIndex = (band: string) => {
  const i = ALL_BANDS.indexOf(band);
  return i < 0 ? ALL_BANDS.length : i;
};

/**
 * The bands of `list` that the station works on, in `list`'s order, plus `keep` (the band
 * being worked, say) if `list` has it. With none chosen, or none of `list` chosen (a
 * VHF-only station looking at an HF chart), it's the whole list.
 */
export function stationBands(
  chosen: readonly string[] | null | undefined,
  list: readonly string[],
  keep?: string | null,
): string[] {
  if (!chosen || chosen.length === 0) return [...list];
  const kept = list.filter((b) => chosen.includes(b) || b === keep);
  return kept.some((b) => chosen.includes(b)) ? kept : [...list];
}

/**
 * The bands to offer in a band picker: the station's bands, or `fallback` when none are
 * chosen. Any of `keep` (the band already picked, say) is offered too, so a choice made
 * before the station's bands were set still shows. Long wavelength first.
 */
export function bandChoices(
  chosen: readonly string[] | null | undefined,
  fallback: readonly string[],
  ...keep: (string | null | undefined)[]
): string[] {
  const base = chosen && chosen.length > 0 ? [...chosen] : [...fallback];
  for (const b of keep) if (b && !base.includes(b)) base.push(b);
  return base.sort((a, b) => bandIndex(a) - bandIndex(b));
}
