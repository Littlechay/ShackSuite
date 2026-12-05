// Downloads the sources the map data is built from into ./sources (not kept in git).
// Each is pinned, so a rebuild gives the same data until a version here is changed.
//
//   Natural Earth 1:10m admin-1 states and provinces (public domain), naturalearthdata.com
//   CQ and ITU zones, HB9HIL/hamradio-zones-geojson (MIT)
//   DXCC entities with their ISO 3166 country codes, k0swe/dxcc-json (Apache-2.0)
//   Big CTY cty.csv (AD1C, country-files.com): entity numbers, primary prefixes and positions.
//     Free to use; download the current one, or pass its path to build.mjs as CTY=...

import { mkdir, writeFile } from "node:fs/promises";

const SOURCES = {
  "ne_10m_admin_1_states_provinces.geojson":
    "https://raw.githubusercontent.com/nvkelso/natural-earth-vector/v5.1.2/geojson/ne_10m_admin_1_states_provinces.geojson",
  "cqzones.geojson":
    "https://raw.githubusercontent.com/HB9HIL/hamradio-zones-geojson/091b813f35c899af194d028d3841fc10b16fbd45/cqzones.geojson",
  "ituzones.geojson":
    "https://raw.githubusercontent.com/HB9HIL/hamradio-zones-geojson/091b813f35c899af194d028d3841fc10b16fbd45/ituzones.geojson",
  "dxcc.json":
    "https://raw.githubusercontent.com/k0swe/dxcc-json/d9b36ad02e212ae2d2207422ffc5a373bfb67a26/dxcc.json",
  "cty.csv": "https://www.country-files.com/bigcty/cty.csv",
};

await mkdir(new URL("./sources/", import.meta.url), { recursive: true });
for (const [name, url] of Object.entries(SOURCES)) {
  process.stdout.write(`${name} … `);
  const response = await fetch(url);
  if (!response.ok) throw new Error(`${url}: HTTP ${response.status}`);
  const body = Buffer.from(await response.arrayBuffer());
  await writeFile(new URL(`./sources/${name}`, import.meta.url), body);
  console.log(`${(body.length / 1e6).toFixed(1)} MB`);
}
