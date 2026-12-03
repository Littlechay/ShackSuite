# Clients

Each client app ships as its own thin [Tauri](https://tauri.app) binary, so a user who only wants the DX cluster installs only that. The apps share the component library and generated API client in `frontend/`. See the project specification, Section 5.2.

Planned clients (Phase 1, specification Section 6.1):

- Logbook
- DX Cluster
- Propagation / Greyline
- Station Map
- Radio (CAT) control
- Satellite tracking
- Rotator control
- WSJT-X bridge
- Contest

**Not scaffolded yet.** This waits on the frontend framework decision (specification Section 11, item 10), because the framework shapes the Tauri project setup.
