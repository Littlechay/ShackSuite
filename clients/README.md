# Clients

Each client app ships as its own thin [Tauri](https://tauri.app) binary, so a user who only wants the DX cluster installs only that. The apps share the package in `frontend/shack-ui` (generated API types and client). See the project specification, Section 5.2.

| Client | Status |
|---|---|
| [`logbook`](logbook) | Working: log view, QSO entry, ADIF import and export, station settings |
| DX Cluster | Planned |
| Propagation / Greyline | Planned |
| Station Map | Planned |
| Radio (CAT) control | Planned |
| Satellite tracking | Planned |
| Rotator control | Planned |
| WSJT-X bridge | Planned |
| Contest | Planned |

## Layout of a client

```
clients/logbook/
  src/            Svelte 5 + TypeScript UI (Vite)
  src-tauri/      the Tauri shell (Rust). Its own Cargo workspace, so the server's
                  builds don't need the platform's webview libraries
  app-icon.png    source for the icon set (regenerate with: npx tauri icon app-icon.png)
```

Clients talk to the Shack Server over HTTP; they don't start it. Run the server first (see the top-level README). The server's address can be changed in the client's Settings view.
