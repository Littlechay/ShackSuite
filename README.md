# Shack Suite

A suite of ham radio tools (logbook, DX cluster, CAT control, satellite tracking, rotator control, contest logging and more) that work together through one common API, and that can each be used on their own.

**Status:** early. The server stores QSOs and station settings and imports and exports ADIF, and there is a first client, the Logbook (log view, QSO entry, ADIF import and export, editing, a DX cluster view, a world map and a WSJT-X view).

<img width="1342" height="907" alt="image" src="https://github.com/user-attachments/assets/2fda1f77-2914-4657-9b80-af699acf2794" />


## Installing

Download the latest release from the [Releases page](https://github.com/littlechay/rustlogger/releases):

- **Shack Suite** (`ShackSuite_…`): the Shack Server and the Logbook together. Most people want this. The Logbook starts the server when it opens and stops it when it closes.
- **Shack Suite Logbook** (`ShackSuite-Logbook_…`): the Logbook on its own, for a server run separately.
- **Shack Suite Server** (`ShackSuite-Server_…`): the server on its own, for a headless machine (including a Raspberry Pi).

There are installers for Windows, Linux and macOS (Apple silicon). The release notes say which file is which, and how to get past the warnings for unsigned programs. Radio control needs [Hamlib](https://hamlib.github.io) installed. How releases are made is in [`RELEASING.md`](RELEASING.md).

## Design documents

- [`shack-suite-project-specification.md`](shack-suite-project-specification.md): vision, architecture, technology stack, phasing and open questions
- [`shack-suite-data-model-and-sync-design.md`](shack-suite-data-model-and-sync-design.md): database design and external sync (QRZ, LoTW, ClubLog, eQSL)

## User manual

The Logbook's manual is in [`clients/logbook/manual`](clients/logbook/manual/README.md): a guide and reference covering every screen, setting, key and status, plus troubleshooting and a glossary. The same chapters are built into the program and shown on its **Help** tab; press F1 on any screen for the chapter about it. A change to what the operator sees or does updates the manual in the same pull request, and `npm run check` fails if a chapter, link or anchor is broken or a tab has no chapter.

## How it fits together

A **Shack Server** is the only process that touches the database and the hardware (rig, rotator). Every app in the suite is a **client** that talks to it over a versioned REST and WebSocket API. In Phase 1 the server listens on localhost only; networked and multi-operator use is Phase 2.

## Layout

| Path | What it is |
|---|---|
| `crates/shackcore` | Shared Rust types and logic, used by the server and by the native side of each client |
| `crates/shack-server` | The Shack Server (Rust, tokio + axum, SQLite via sqlx). Database migrations are in `crates/shack-server/migrations/` |
| `clients/` | The client apps (Tauri + Svelte). The Logbook is in `clients/logbook`; see `clients/README.md` |
| `frontend/shack-ui` | Shared frontend package: TypeScript API types generated from the server's OpenAPI description, a typed client, helpers. See `frontend/README.md` |

## Building from source

You need a recent stable [Rust toolchain](https://rustup.rs) and a C compiler, because SQLite is compiled from source during the build. On Windows that means the Microsoft C++ Build Tools ("Desktop development with C++" workload), which Rust needs anyway; on Linux, `build-essential` or your distribution's equivalent.

Rig control uses [Hamlib](https://hamlib.github.io)'s `rigctld`, which the server finds on the PATH or in Hamlib's usual install folder. It is only needed to control a radio; the rig tests use its dummy radio and pass without running when it is missing (Debian and Ubuntu: `sudo apt install libhamlib-utils`).

```sh
cargo run -p shack-server
```

Then, in another terminal:

```sh
curl http://127.0.0.1:8731/api/v1/health
curl http://127.0.0.1:8731/api/v1/openapi.json
```

In PowerShell, use `curl.exe` (plain `curl` is an alias for something else), or just open the URLs in a browser.

Try the logbook API (PowerShell users: `curl.exe`, and quote JSON carefully or use a file with `-d @file.json`):

```sh
curl -X PUT  http://127.0.0.1:8731/api/v1/station -d '{"callsign":"G4ABC","grid_square":"IO91wm"}'
curl -X POST http://127.0.0.1:8731/api/v1/qsos -d '{"callsign":"DL1XX","band":"20m","mode":"CW","qso_date":"2026-02-01","time_on":"10:00"}'
curl http://127.0.0.1:8731/api/v1/qsos
curl -X POST http://127.0.0.1:8731/api/v1/adif/import --data-binary @mylog.adi
curl -o export.adi http://127.0.0.1:8731/api/v1/adif/export
```

ADIF import matches QSOs already in the log (callsign, mode, band, start time within a few minutes) and, by default, fills in details they lack, such as confirmations and names from an online logbook, without replacing anything you typed. Choose `?mode=overwrite` or `?mode=skip` to change that, and `?dry_run=true` to preview. It reports anything it could not use; see Section 12 of the data model document for the details and known gaps.

DX cluster: choose a node under **DX Cluster, Node settings** in the Logbook (or `PUT /api/v1/cluster/settings`), then Connect. The server keeps the connection, stores the spots and pushes them to every open client; each spot is marked with whether your log already has that station on that band and mode.

```sh
curl http://127.0.0.1:8731/api/v1/cluster/status
curl "http://127.0.0.1:8731/api/v1/spots?band=20m,40m&mode=CW&max_age_minutes=60"
curl -N http://127.0.0.1:8731/api/v1/events        # live stream; Ctrl+C to stop
```

To edit or delete a QSO, open it in the Log and choose Edit or Delete (`PATCH` and `DELETE /api/v1/qsos/{id}`).

DXCC: load a Country Files file (Big CTY's `cty.csv` or `cty.dat`) with the button at the bottom of the DX Cluster tab, and spots show their country and a status: ATNO, New band, New mode, New call, Worked or Confirmed.

World map: the **Map** tab shows a Mercator world map centred on your station's longitude (from the grid square in Settings), with night and twilight shading and the greyline, Maidenhead grid squares and distance rings. It plots any mix of three sources: **cluster spots** (circles), **stations WSJT-X has heard** at any point in an exchange, not only CQs (diamonds), and **stations in the log** (squares). Spots and heard stations are coloured by need and drawn with their great-circle path; logged stations by whether they are confirmed. A station is placed at its locator when one is known, otherwise at the middle of its country (drawn hollow) once `cty.dat` is loaded. Drag the map to any longitude and choose **Make default** to open it there, or set the default under **Settings, Map**. Point at a station for its details, or anywhere for the locator, distance and beam heading, short and long path. The coastlines are bundled, so it works offline.

Colours: nothing in the apps is shown by colour alone. Statuses carry a word or symbol, map marks differ in shape, size and fill (a confirmed log station is solid, an unconfirmed one hollow; a dashed ring means it is placed by country only), and every colour pair that must be told apart is checked for contrast (WCAG 2 AA) and for protanopia, deuteranopia and tritanopia. `npm run check` runs that check (`clients/logbook/scripts/check-colours.mjs`); run it after changing a colour.

```sh
curl "http://127.0.0.1:8731/api/v1/log/stations?band=20m,40m&limit=100"   # the log, one entry per callsign, with positions
```

QRZ.com: under **Settings, QRZ.com** enter your QRZ username and password for callsign lookups, and your logbook's API key (from its Settings page on QRZ.com) to upload QSOs, then choose **Test**. New QSO then fills in name, QTH, grid and country as you type a callsign, without overwriting anything you typed yourself. With upload switched on, new QSOs, and ones you change, go to your QRZ logbook every few minutes, starting from the day you switch it on unless you choose an earlier date. The password and key are stored encrypted with a key kept in `machine.key` next to the database: keep that file private, and copy it with the database only if you want the credentials to come too.

WSJT-X: in WSJT-X choose File, Settings, Reporting, and set the UDP Server to `127.0.0.1` and port `2237`. The WSJT-X tab then shows what WSJT-X is doing and its decodes (each marked with the sending station's status), and contacts you log in WSJT-X appear in the Log by themselves. To call a station from the Logbook (the WSJT-X tab's **Call** button, a double-click on a decode, or a click on a station on the map), also tick **Accept UDP requests** in the same Reporting settings. This works the same with WS (formerly WSJT-X Improved), JTDX and other programs that speak the WSJT-X protocol.

The port defaults to 8731 (a placeholder) and can be changed with the `SHACK_SERVER_PORT` environment variable.

The server keeps its data in a SQLite file: `shack.db` in your per-user data folder (on Windows, `%APPDATA%\ShackSuite\data`), or wherever the `SHACK_DB_PATH` environment variable points. The file is created on first run, and schema migrations are applied automatically on every start.

The server publishes an OpenAPI description of its API at `/api/v1/openapi.json`, so clients and tools can be written in any language.

## Running the Logbook

You need [Node.js](https://nodejs.org) (the current LTS release) as well as Rust. On Windows the app uses the Edge WebView2 runtime, which is already part of current Windows 10 and 11.

```sh
npm install          # once, and after dependencies change
cargo run -p shack-server        # terminal 1: the server
npm run logbook                  # terminal 2: opens the Logbook window
```

The first run compiles the Tauri shell, which takes a few minutes. The Logbook finds the server at `http://127.0.0.1:8731`; change the address in its Settings view. Enter your callsign under Settings first, then use **New QSO**, or bring in an existing log under **Import / Export**.

For quick UI work without the native window, `npm run dev -w logbook` serves the same UI at http://127.0.0.1:1420 for a browser.

## Checks

CI runs these on every pull request, on Linux and Windows. Please run them locally first:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
npm run check        # type-check the frontend
npm test             # frontend unit tests
```

The Tauri shell is a separate Cargo workspace (it needs the platform's webview libraries): to check it, run `cargo clippy -- -D warnings` in `clients/logbook/src-tauri`.

## Licence

Released under the GNU General Public License, version 3 only (SPDX identifier `GPL-3.0-only`). See [`LICENSE`](LICENSE).
