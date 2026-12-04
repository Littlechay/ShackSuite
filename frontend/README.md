# Frontend

Shared frontend code used by every client, as the npm package `@shacksuite/ui` in `frontend/shack-ui`:

- `src/schema.d.ts`: TypeScript types **generated from the server's OpenAPI description**, so they cannot drift from the server. `openapi.json` is the description they were generated from. Both are committed.
- `src/api.ts`: a small typed client (`createApi(baseUrl)`) with one method per endpoint and an `ApiError` that carries the server's message.
- `src/bands.ts`, `src/entry.ts`: helpers shared by logging screens (band from frequency, mode defaults, time and date entry).
- `src/geo.ts`: Maidenhead locators, great-circle distance, beam headings (short and long path), and where the sun is overhead.
- `src/mapPoints.ts`: turns cluster spots, stations heard by WSJT-X and stations in the log into one kind of map point (position, colour, details).
- `src/mercator.ts`: the state of a Mercator world map (centre longitude, zoom) and how dragging and zooming change it, independent of any drawing library.

Regenerate the types after changing the server's API:

```sh
npm run gen:api
```

This runs `cargo run -p shack-server -- --print-openapi` and then `openapi-typescript`. CI fails if the committed files are out of date.

Shared Svelte components (a spot table, the world map and so on) will move here once a second client needs them. The choice of framework (Svelte 5) is recorded in the project specification, Section 11, item 10.

The world map (`clients/logbook/src/lib/map/`) is drawn with [d3-geo](https://d3js.org/d3-geo) on a canvas, from Natural Earth coastlines bundled through the `world-atlas` package. That needs no tile server and no internet connection, has no attribution or licence terms to carry (Natural Earth is public domain; d3-geo is ISC), and can show any projection, including the azimuthal equidistant map planned for beam headings. A tiled slippy map (MapLibre GL or Leaflet, item 12 in the specification) is still an option for street-level views, such as a station map of worked stations.
