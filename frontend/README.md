# Frontend

Shared frontend code used by every client:

- a typed API client (REST and WebSocket), generated from the server's OpenAPI description at `/api/v1/openapi.json` so it cannot drift from the server
- a UI component library (station settings panel, help dialog, spot table, base map layer and so on)

See the project specification, Sections 3.3 and 5.

**Not scaffolded yet.** This waits on the frontend framework decision (specification Section 11, item 10) and the map library decision (item 12).
