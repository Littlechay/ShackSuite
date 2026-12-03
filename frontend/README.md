# Frontend

Shared frontend code used by every client, as the npm package `@shacksuite/ui` in `frontend/shack-ui`:

- `src/schema.d.ts`: TypeScript types **generated from the server's OpenAPI description**, so they cannot drift from the server. `openapi.json` is the description they were generated from. Both are committed.
- `src/api.ts`: a small typed client (`createApi(baseUrl)`) with one method per endpoint and an `ApiError` that carries the server's message.
- `src/bands.ts`, `src/entry.ts`: helpers shared by logging screens (band from frequency, mode defaults, time and date entry).

Regenerate the types after changing the server's API:

```sh
npm run gen:api
```

This runs `cargo run -p shack-server -- --print-openapi` and then `openapi-typescript`. CI fails if the committed files are out of date.

Shared Svelte components (a spot table, a map layer and so on) will move here once a second client needs them. The choice of framework (Svelte 5) is recorded in the project specification, Section 11, item 10. The map library (item 12) is still open.
