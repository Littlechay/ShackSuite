# Shack Suite

A suite of ham radio tools (logbook, DX cluster, CAT control, satellite tracking, rotator control, contest logging and more) that work together through one common API, and that can each be used on their own.

**Status:** early scaffold. Nothing here is usable yet.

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
| `clients/` | The client apps (Tauri). Not scaffolded yet, see `clients/README.md` |
| `frontend/` | Shared frontend component library and generated API client. Not scaffolded yet, see `frontend/README.md` |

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

The port defaults to 8731 (a placeholder) and can be changed with the `SHACK_SERVER_PORT` environment variable.

The server keeps its data in a SQLite file: `shack.db` in your per-user data folder (on Windows, `%APPDATA%\ShackSuite\data`), or wherever the `SHACK_DB_PATH` environment variable points. The file is created on first run, and schema migrations are applied automatically on every start.

The server publishes an OpenAPI description of its API at `/api/v1/openapi.json`, so clients and tools can be written in any language.

## Checks

CI runs these on every pull request, on Linux and Windows. Please run them locally first:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

## Licence

Released under the GNU General Public License, version 3 only (SPDX identifier `GPL-3.0-only`). See [`LICENSE`](LICENSE).
