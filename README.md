# Shack Suite

A suite of ham radio tools (logbook, DX cluster, CAT control, satellite tracking, rotator control, contest logging and more) that work together through one common API, and that can each be used on their own.

**Status:** early. The server stores QSOs and station settings and imports and exports ADIF, and there is a first client, the Logbook (log view, QSO entry, ADIF import and export).

## Design documents

- [`shack-suite-project-specification.md`](shack-suite-project-specification.md): vision, architecture, technology stack, phasing and open questions
- [`shack-suite-data-model-and-sync-design.md`](shack-suite-data-model-and-sync-design.md): database design and external sync (QRZ, LoTW, ClubLog, eQSL)

## How it fits together

A **Shack Server** is the only process that touches the database and the hardware (rig, rotator). Every app in the suite is a **client** that talks to it over a versioned REST and WebSocket API. In Phase 1 the server listens on localhost only; networked and multi-operator use is Phase 2.

## Layout

| Path | What it is |
|---|---|
| `crates/shackcore` | Shared Rust types and logic, used by the server and by the native side of each client |
| `crates/shack-server` | The Shack Server (Rust, tokio + axum, SQLite via sqlx). Database migrations are in `crates/shack-server/migrations/` |
| `clients/` | The client apps (Tauri + Svelte). The Logbook is in `clients/logbook`; see `clients/README.md` |
| `frontend/shack-ui` | Shared frontend package: TypeScript API types generated from the server's OpenAPI description, a typed client, helpers. See `frontend/README.md` |

## Getting started

You need a recent stable [Rust toolchain](https://rustup.rs) and a C compiler, because SQLite is compiled from source during the build. On Windows that means the Microsoft C++ Build Tools ("Desktop development with C++" workload), which Rust needs anyway; on Linux, `build-essential` or your distribution's equivalent.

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
