// Builds the Logbook's offline map data from the files fetch.mjs downloads:
//
//   entities-detail.json, entities-coarse.json  DXCC entities as TopoJSON (object `entities`,
//                                               property `e`: the ADIF entity number)
//   entity-points.json                          every current entity: number, primary prefix,
//                                               name and position, and whether it has a shape
//   regions.json                                US states, Canadian provinces, Australian states
//                                               and Japanese prefectures (property `r`: ISO
//                                               3166-2, `n`: name)
//   zones.json                                  CQ zones (`cq`) and ITU zones (`itu`), property
//                                               `z`: the zone; label positions in `zones-labels`
//
// Natural Earth has countries and their first-level divisions, not DXCC entities. Each piece
// of land (every polygon of every division) is given the entity it belongs to: by a box
// around an island entity's islands, by division (Alaska, Asiatic Russia), and otherwise by
// its country's main entity. Entities with no land at this scale (reefs, small atolls) are in
// entity-points.json only, and the map draws them as dots.
//
// Run: npm install && npm run fetch && npm run build  (CTY=path/to/cty.csv to use another)

import { readFile, writeFile, mkdir } from "node:fs/promises";
import mapshaper from "mapshaper";
import { geoCentroid } from "d3-geo";

const SRC = new URL("./sources/", import.meta.url);
const OUT = new URL("../../clients/logbook/src/lib/map/data/", import.meta.url);
const read = async (name) => JSON.parse(await readFile(new URL(name, SRC), "utf8"));

// ---- Entities, from Big CTY -------------------------------------------------------------

const ctyText = await readFile(process.env.CTY ?? new URL("cty.csv", SRC), "utf8");
/** ADIF number → { prefix, name, lat, lon } for each DXCC entity (not WAE-only areas). */
const entities = new Map();
for (const line of ctyText.split(/\r?\n/)) {
  const f = line.split(",");
  if (f.length < 10 || f[0].startsWith("*")) continue;
  const n = Number(f[2]);
  entities.set(n, {
    n,
    p: f[0],
    name: f[1],
    lat: Number(f[6]),
    lon: -Number(f[7]), // Country Files give degrees west
  });
}
if (entities.size < 300) throw new Error(`cty.csv has only ${entities.size} entities`);

// Each country's entities, from k0swe/dxcc-json (which gives each entity an ISO 3166 code).
const iso = new Map();
for (const e of (await read("dxcc.json")).dxcc) {
  if (e.deleted || !entities.has(e.entityCode)) continue;
  const list = iso.get(e.countryCode) ?? [];
  list.push(e.entityCode);
  iso.set(e.countryCode, list);
}

/** The main entity of a country with several. Others are found by box or division below. */
const MAIN = {
  AQ: 13, AS: 9, AU: 150, BR: 108, CA: 1, CK: 234, CL: 112, CN: 318, CO: 116, CR: 308,
  DK: 221, EC: 120, ES: 281, FI: 224, FJ: 176, FR: 227, GB: 223, GQ: 49, GR: 236, IN: 324,
  IT: 248, JP: 339, KI: 301, MU: 165, MX: 50, MY: 299, NC: 162, NL: 263, NO: 266, NZ: 170,
  PF: 175, PN: 172, PR: 202, PT: 272, RU: 54, SB: 185, SH: 250, TF: 131, TW: 386, US: 291,
  VE: 148, ZA: 462, NF: 189, GS: 235,
};

/** Natural Earth divisions that are entities of their own, by ISO 3166-2 code. */
const DIVISIONS = {
  "US-AK": 6, "US-HI": 110, "RU-KGD": 126, "EC-W": 71, "IN-AN": 11, "IN-LD": 142,
  "MY-12": 46, "MY-13": 46, "MY-15": 46, "PT-20": 149, "PT-30": 256, "GR-69": 180,
  "SH-AC": 205, "SH-HL": 250, "SH-TA": 274, "NO-21": 259, "NO-22": 118,
  "FR-GF": 63, "FR-GP": 79, "FR-MQ": 84, "FR-RE": 453, "FR-YT": 169,
  "NL-BQ1": 520, "NL-BQ2": 519, "NL-BQ3": 519,
};

/** Divisions by name, for those Natural Earth gives no usable code. */
const NAMED = {
  "Bouvet Island": 24,
  "Sint Eustatius": 519,
};

/** Natural Earth's areas without an ISO code (`-1`), by name. */
const UNCODED = {
  "Akrotiri Sovereign Base Area": 283,
  "Dhekelia Sovereign Base Area": 283,
  "Baykonur Cosmodrome": 130,
  "Clipperton Island": 36,
  "Coral Sea Islands": 303,
  "Indian Ocean Territories": 35,
  "Northern Cyprus": 215,
  "Siachen Glacier": 324,
  "Somaliland": 232,
  "Spratly Is.": 247,
  "US Naval Base Guantanamo Bay": 105,
};

/** Asiatic Russia: these federal districts (Natural Earth's `region`). */
const ASIATIC_RUSSIA = new Set(["Urals", "Siberian", "Far Eastern"]);

/** Island entities by a box around their islands: [entity, south, north, west, east, country]
 *  (the country, if given, must match). The first box a piece of land falls in wins. */
const BOXES = [
  [61, 79.5, 82.0, 35, 66, "RU"], // Franz Josef Land
  [118, 70.7, 71.3, -9.2, -7.8], // Jan Mayen (in Nordland in Natural Earth)
  [138, 28.3, 28.5, -178.5, -178.2], // Kure
  [174, 28.1, 28.35, -177.5, -177.2], // Midway
  [123, 16.6, 16.9, -169.7, -169.4], // Johnston
  [297, 19.2, 19.4, 166.5, 166.8], // Wake
  [20, -0.5, 1.0, -177.0, -176.3], // Baker and Howland
  [197, 5.8, 5.95, -162.2, -161.9], // Palmyra
  [197, -0.45, -0.3, -160.1, -159.9], // Jarvis
  [182, 18.3, 18.5, -75.1, -74.9], // Navassa
  [43, 18.36, 18.4, -67.5, -67.46], // Desecheo
  [515, -11.15, -11.0, -171.15, -171.0], // Swains
  [211, 43.85, 44.1, -60.3, -59.6], // Sable
  [252, 47.15, 47.3, -60.25, -60.05], // St Paul
  [147, -31.9, -31.4, 158.9, 159.4], // Lord Howe (and Ball's Pyramid)
  [153, -54.9, -54.4, 158.6, 159.1], // Macquarie
  [171, -17.6, -17.2, 155.6, 156.1], // Mellish Reef
  [38, -12.3, -11.8, 96.7, 97.0], // Cocos (Keeling)
  [35, -10.7, -10.3, 105.4, 105.9], // Christmas
  [56, -4.0, -3.7, -32.6, -32.3], // Fernando de Noronha
  [253, 0.8, 1.0, -29.45, -29.2], // St Peter and St Paul
  [273, -20.6, -20.3, -29.4, -28.7], // Trindade and Martim Vaz
  [47, -27.3, -26.3, -109.6, -105.2], // Easter (and Sala y Gómez)
  [125, -34.0, -33.4, -81.0, -78.6], // Juan Fernández
  [217, -26.5, -26.1, -80.2, -79.8], // Desventuradas
  [161, 3.9, 4.1, -81.7, -81.5], // Malpelo
  [216, 12.0, 16.2, -82.0, -79.6, "CO"], // San Andrés and Providencia
  [37, 5.4, 5.7, -87.2, -86.9], // Cocos Island
  [21, 38.5, 40.2, 1.0, 4.5, "ES"], // Balearic
  [29, 27.4, 29.5, -18.4, -13.3, "ES"], // Canary
  [32, 35.1, 36.0, -5.45, -2.35, "ES"], // Ceuta, Melilla and Spain's North African islands
  [460, -12.6, -12.2, 176.9, 177.3], // Rotuma
  [489, -22.4, -21.6, 174.4, 175.0], // Conway Reef
  [214, 41.3, 43.1, 8.5, 9.6, "FR"], // Corsica
  [235, -55.1, -53.8, -38.6, -35.5], // South Georgia
  [240, -59.6, -56.2, -28.4, -26.1], // South Sandwich
  [195, -1.5, -1.3, 5.5, 5.7], // Annobón
  [40, 34.7, 35.75, 23.3, 26.4, "GR"], // Crete
  [45, 35.3, 37.7, 26.2, 28.4, "GR"], // Dodecanese
  [225, 38.8, 41.35, 8.0, 9.9, "IT"], // Sardinia
  [177, 24.2, 24.35, 153.9, 154.05], // Minami-Tori-shima
  [192, 24.0, 27.8, 140.8, 142.4, "JP"], // Ogasawara
  [192, 20.3, 20.5, 136.0, 136.2, "JP"], // Okino-Tori-shima counts with Ogasawara
  [490, -0.95, -0.8, 169.4, 169.7], // Banaba
  [31, -5.0, -2.5, -175.0, -170.5, "KI"], // Phoenix
  [48, -12.0, 6.5, -162.0, -150.0, "KI"], // Line
  [4, -10.6, -10.3, 56.4, 56.8], // Agaléga
  [4, -16.9, -16.0, 59.4, 59.8], // St Brandon
  [207, -19.9, -19.6, 63.2, 63.6], // Rodrigues
  [204, 18.2, 19.4, -115.0, -110.5], // Revillagigedo
  [512, -21.6, -19.0, 157.9, 159.1, "NC"], // Chesterfield
  [34, -44.6, -43.4, -177.2, -175.7], // Chatham
  [133, -31.6, -29.0, -179.2, -177.6], // Kermadec
  [16, -53.0, -47.2, 165.5, 180.0, "NZ"], // Auckland, Campbell and the other sub-Antarctic islands
  [508, -28.0, -21.5, -155.0, -143.5, "PF"], // Austral
  [509, -11.0, -7.5, -141.0, -138.0, "PF"], // Marquesas
  [513, -24.75, -24.6, -124.9, -124.7], // Ducie
  [507, -12.5, -8.5, 165.5, 168.9, "SB"], // Temotu
  [131, -50.0, -48.3, 68.3, 70.7], // Kerguelen
  [41, -46.7, -45.8, 50.0, 52.5], // Crozet
  [10, -39.0, -37.6, 77.3, 77.8], // Amsterdam and St Paul
  [99, -11.7, -11.4, 47.2, 47.5], // Glorioso
  [124, -17.2, -16.9, 42.6, 42.8], // Juan de Nova
  [124, -22.5, -22.2, 40.2, 40.5], // Europa
  [276, -16.0, -15.8, 54.4, 54.6], // Tromelin
  [505, 20.6, 20.8, 116.6, 116.8], // Pratas
  [17, 15.6, 15.75, -63.7, -63.55], // Aves
  [201, -47.1, -46.5, 37.5, 38.1], // Prince Edward and Marion
  [241, -63.4, -60.8, -63.0, -53.5], // South Shetland
  [238, -61.2, -60.3, -46.9, -44.3], // South Orkney
  [199, -69.0, -68.7, -91.0, -90.4], // Peter I
  [191, -12.0, -8.5, -166.0, -157.0, "CK"], // North Cook Islands
];

/** The UK's four countries, by Natural Earth's `gu_a3`. */
const UK = { ENG: 223, SCT: 279, WLS: 294, NIR: 265 };

function entityOf(props, part) {
  const [lon, lat] = geoCentroid(part);
  const country = props.iso_a2;
  for (const [e, s, n, w, east, only] of BOXES) {
    if (only && only !== country) continue;
    if (lat >= s && lat <= n && lon >= w && lon <= east) return e;
  }
  const division = DIVISIONS[props.iso_3166_2] ?? NAMED[props.name];
  if (division) return division;
  if (country === "RU" && ASIATIC_RUSSIA.has(props.region)) return 15;
  if (country === "GB") return UK[props.gu_a3] ?? 223;
  if (country === "-1") return UNCODED[props.admin] ?? null;
  if (MAIN[country]) return MAIN[country];
  const list = iso.get(country);
  return list?.length === 1 ? list[0] : null;
}

// ---- Cut Natural Earth's divisions into pieces of land, and give each an entity ----------

const admin1 = await read("ne_10m_admin_1_states_provinces.geojson");
const pieces = [];
const regions = [];
const lost = new Map();
const REGION_COUNTRIES = new Set(["US", "CA", "AU", "JP"]);
for (const f of admin1.features) {
  const g = f.geometry;
  if (!g) continue;
  const polys = g.type === "Polygon" ? [g.coordinates] : g.coordinates;
  for (const coordinates of polys) {
    const part = { type: "Polygon", coordinates };
    const e = entityOf(f.properties, part);
    if (e === null || !entities.has(e)) {
      const key = `${f.properties.admin} / ${f.properties.name}`;
      lost.set(key, (lost.get(key) ?? 0) + 1);
      continue;
    }
    pieces.push({ type: "Feature", properties: { e }, geometry: part });
  }
  if (REGION_COUNTRIES.has(f.properties.iso_a2) && /^[A-Z]{2}-[A-Z0-9]{1,3}$/.test(f.properties.iso_3166_2)) {
    regions.push({
      type: "Feature",
      properties: { r: f.properties.iso_3166_2, n: f.properties.name },
      geometry: g,
    });
  }
}
if (lost.size) console.warn("Land with no entity (dropped):", Object.fromEntries(lost));

const shaped = new Set(pieces.map((p) => p.properties.e));
const missing = [...entities.values()].filter((e) => !shaped.has(e.n));
console.log(`${shaped.size} entities with shapes; ${missing.length} as dots:`, missing.map((e) => e.p).join(" "));

// ---- Topology and simplification (mapshaper) ----------------------------------------------

async function topo(features, layer, commands) {
  const out = await mapshaper.applyCommands(
    `-i in.json name=${layer} ${commands} -o out.json format=topojson`,
    { "in.json": JSON.stringify({ type: "FeatureCollection", features }) },
  );
  return out["out.json"].toString();
}

const write = async (name, text) => {
  await writeFile(new URL(name, OUT), text);
  console.log(`${name}: ${(text.length / 1e6).toFixed(2)} MB`);
};

await mkdir(OUT, { recursive: true });
const dissolve = "-dissolve e -clean";
await write(
  "entities-detail.json",
  await topo(pieces, "entities", `${dissolve} -simplify 40% keep-shapes -o quantization=400000`),
);
await write(
  "entities-coarse.json",
  await topo(pieces, "entities", `${dissolve} -simplify 1.5% keep-shapes -filter-islands min-area=40km2 -o quantization=20000`),
);
await write(
  "regions.json",
  await topo(regions, "regions", "-dissolve r copy-fields=n -clean -simplify 8% keep-shapes -o quantization=50000"),
);

const zoneFeatures = async (file, numberKey, labelKey) =>
  (await read(file)).features.map((f) => ({
    type: "Feature",
    properties: { z: f.properties[numberKey], at: f.properties[labelKey] },
    geometry: f.geometry,
  }));
const cq = await zoneFeatures("cqzones.geojson", "cq_zone_number", "cq_zone_name_loc");
const itu = await zoneFeatures("ituzones.geojson", "itu_zone_number", "itu_zone_name_loc");
const zonesTopo = await mapshaper.applyCommands(
  "-i cq.json itu.json combine-files -clean -simplify 25% keep-shapes -o zones.json format=topojson quantization=50000",
  {
    "cq.json": JSON.stringify({ type: "FeatureCollection", features: cq.map((f) => ({ ...f, properties: { z: f.properties.z } })) }),
    "itu.json": JSON.stringify({ type: "FeatureCollection", features: itu.map((f) => ({ ...f, properties: { z: f.properties.z } })) }),
  },
);
await write("zones.json", zonesTopo["zones.json"].toString());
// Where each zone's number goes: [lat, lon] as the source gives it.
await write(
  "zone-labels.json",
  JSON.stringify({
    cq: Object.fromEntries(cq.map((f) => [f.properties.z, f.properties.at])),
    itu: Object.fromEntries(itu.map((f) => [f.properties.z, f.properties.at])),
  }),
);

await write(
  "entity-points.json",
  JSON.stringify(
    [...entities.values()]
      .sort((a, b) => a.n - b.n)
      .map((e) => ({ n: e.n, p: e.p, name: e.name, lat: e.lat, lon: e.lon, shape: shaped.has(e.n) })),
  ),
);
