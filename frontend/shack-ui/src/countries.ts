/** Everyday names for DXCC entities whose official Country Files names are long or formal.
 *  The full name is still shown as a tooltip and in the log. */
const SHORT: Record<string, string> = {
  "United States": "USA",
  "Fed. Rep. of Germany": "Germany",
  "Federal Republic of Germany": "Germany",
  "European Russia": "Russia (Europe)",
  "Asiatic Russia": "Russia (Asia)",
  "Republic of Korea": "South Korea",
  "DPR of Korea": "North Korea",
  "United Arab Emirates": "UAE",
  "Czech Republic": "Czechia",
  "Slovak Republic": "Slovakia",
  "Bosnia-Herzegovina": "Bosnia",
  "Dominican Republic": "Dominican Rep.",
  "Central African Republic": "C. African Rep.",
  "Dem. Rep. of the Congo": "DR Congo",
  "Democratic Republic of the Congo": "DR Congo",
  "Republic of the Congo": "Congo",
  "Republic of Kosovo": "Kosovo",
  "Republic of South Sudan": "South Sudan",
  "Kingdom of Eswatini": "Eswatini",
  "Brunei Darussalam": "Brunei",
  "Timor - Leste": "Timor-Leste",
  "Sov Mil Order of Malta": "SMOM",
  "Pr. Edward & Marion Is.": "Marion Is.",
  "Trinidad & Tobago": "Trinidad",
  "Antigua & Barbuda": "Antigua",
  "St. Kitts & Nevis": "St. Kitts",
  "Andaman & Nicobar Is.": "Andaman Is.",
  "Papua New Guinea": "PNG",
  "Northern Cook Islands": "N. Cook Is.",
  "South Cook Islands": "S. Cook Is.",
  "UK Base Areas on Cyprus": "UK Cyprus Bases",
  "Turks & Caicos Islands": "Turks & Caicos",
  "Bosnia and Herzegovina": "Bosnia",
};

/** A short everyday name for a DXCC entity, or the name itself if it is already short. */
export function shortCountry(name: string | null | undefined): string {
  if (!name) return "";
  return SHORT[name] ?? name;
}
