# Map data

Built by `tools/mapdata` (run `npm install`, `npm run fetch`, `npm run build` there). Don't edit
these files by hand.

| File | Contents | Sources |
|---|---|---|
| `entities-detail.json`, `entities-coarse.json` | DXCC entities (TopoJSON, property `e`: ADIF entity number) | Natural Earth 1:10m admin-1 states and provinces (public domain), regrouped into entities with k0swe/dxcc-json (Apache-2.0) and Big CTY (AD1C) |
| `entity-points.json` | Every current entity: number, primary prefix, name, position, and whether it has an outline | Big CTY |
| `regions.json` | US states, Canadian provinces and territories, Australian states, Japanese prefectures (property `r`: ISO 3166-2) | Natural Earth |
| `zones.json`, `zone-labels.json` | CQ zones (`cq`) and ITU zones (`itu`) | HB9HIL/hamradio-zones-geojson (MIT, notice below) |

## HB9HIL/hamradio-zones-geojson

MIT License

Copyright (c) 2024 HB9HIL

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
