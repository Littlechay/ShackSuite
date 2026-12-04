# Project Specification: Shack Suite

**Status:** Draft for review
**Supersedes:** PyLogger (monolithic single-app prototype)
**Intent:** To be open-sourced on GitHub once an initial working form exists
**License:** GPL-3.0-only
**Stack:** Rust server (axum); Tauri clients sharing a web frontend component library

---

## 1. Vision

Replace the previous monolithic desktop application ("PyLogger") with **Shack Suite** — a suite of smaller, cooperating applications covering the full range of shack functions — logbook, DX cluster spotting, propagation/greyline visualisation, station mapping, radio (CAT) control, satellite tracking, rotator control, digital-mode (WSJT-X) integration, and callsign lookups.

Each application should be independently useful (a user can run just the DX cluster app on its own) while working seamlessly together as a suite for the common case of logbook + CAT control + cluster/spotting running side by side.

The suite must also support running as a **client/server system**, enabling remote control of the shack and multiple simultaneous logging clients against one database (e.g. a club contest station with several operators logging at once).

The intent is to get Shack Suite running in an initial working form and then **open-source it on GitHub**. This shapes several decisions throughout this specification: preference for standard, well-known approaches over bespoke ones, and an expectation of clear documentation so external contributors can understand, extend, and fix bugs in the codebase.

---

## 2. Background

The previous attempt (PyLogger) was a single PySide6 desktop application with one `QMainWindow` hosting all functionality as tabs/panels (cluster view, log view, map view, QSO entry, radio panel, status panel, settings, performance dashboard), sharing one in-process database connection and one settings store. This worked but:

- Coupled unrelated concerns into one binary and one release cycle
- Offered no way to run a subset of functionality independently
- Had no path to networked/remote/multi-operator use

Substantial reference material from that attempt exists (~40 Python modules, ~90 development documents) and will inform — but not dictate — the design of the new suite. Reusable logic (geo/grid-square math, lookup API clients, map rendering approaches, propagation visualisation) will be assessed module-by-module in a later phase. Because the new suite is built in Rust with a web frontend (Section 5), none of this code carries over directly; it serves as a working reference and specification to port from.

---

## 3. Architecture Overview

### 3.1 Core principle: always client–server

Rather than maintaining two separate designs for "solo operator" and "networked multi-operator," the suite uses **one architecture throughout**: a background **Shack Server** is the sole owner of the database and all hardware connections (rig CAT, rotator, etc.). Every user-facing application is a **client** that talks to the Shack Server over a local API — never touching the database or hardware directly.

```
                    ┌─────────────────────┐
                    │     Shack Server      │
                    │  (owns DB + hardware) │
                    └──────────┬───────────┘
                               │ local API (WebSocket/REST)
        ┌──────────┬──────────┼──────────┬──────────────┐
        │          │          │          │              │
    Logbook    DX Cluster   Radio     Satellite      Rotator
     Client      Client    (CAT)      Tracking       Control
                            Client     Client         Client
```

- **Solo operator (Phase 1):** Shack Server runs on `localhost`, auto-started by whichever client launches first (or as a background service). Clients connect to `localhost`. Experience feels identical to a single monolithic app.
- **Club contest / remote shack (Phase 2):** The same server, unmodified in protocol terms, runs on a shack PC or dedicated device (e.g. Raspberry Pi) and accepts connections from clients on the LAN or over the internet.

This means Phase 2 is an extension of network reachability and authentication, not a rewrite of the data or control layer.

The Shack Server will be built in **Rust** (tokio + axum) and the Phase 1 client apps with **Tauri**, with the API described by a generated OpenAPI specification. The full stack, the reasoning behind it and its known risks are set out in Section 5.

### 3.2 Why not a shared SQLite file?

An earlier option considered was each app opening a shared SQLite file directly. This was rejected once the client/server and multi-operator requirements were confirmed:

- SQLite over a network filesystem is unreliable for concurrent writers
- Remote clients (Phase 2) cannot open a local file on another machine at all
- Multiple independent writer processes complicate migrations and locking

Centralising all database and hardware access in one server process removes these problems: there is only ever one writer, and remote access is a natural extension of the same protocol used locally.

### 3.3 Shared code

Three shared pieces are used across the suite (see Section 5):

- **`shackcore`** (Rust crate) — common data models and API types (QSO, Spot, Station Settings, etc.), validation (callsigns, grid squares) and the ADIF/Cabrillo codecs. Used by the server and by the native (Rust) side of each client. The server's OpenAPI description is generated from these types.
- **Generated TypeScript API client** — typed REST and WebSocket access to the server, generated from the OpenAPI description so the frontend cannot drift out of step with the server.
- **Shared UI component library** — common frontend components (e.g. a station-settings panel, a help dialog, a spot table, a base map layer) so behaviour is consistent across apps without duplicating code.

The **Shack Server itself** (not the shared code) owns the database schema and all migrations, since it is the only process that touches the database.

---

## 4. Interoperability: ADIF & Cabrillo

Interoperability with standard amateur radio data formats is a **core specification**, not an optional feature bolted on later.

### 4.1 ADIF (Amateur Data Interchange Format)

- Seamless import and export of logs in ADIF is required.
- ADIF export will also double as a **backup format** for the logbook. Where the standard ADIF field set is insufficient to fully round-trip Shack Suite's own data (e.g. suite-specific metadata not covered by the ADIF spec), well-namespaced custom ADIF fields (per the ADIF convention for application-specific fields) will be used, so that:
  - A plain ADIF export remains readable by any other logging software (ignoring the custom fields it doesn't understand)
  - A Shack Suite-generated ADIF file can still be used as a full backup/restore mechanism for Shack Suite itself, custom fields included
- Import should tolerate ADIF files from other common logging software, not just round-trip Shack Suite's own exports.

### 4.2 Cabrillo (contest log format)

- Cabrillo export is required for contest logging, as the standard submission format for contest results.
- Cabrillo is export-only in typical use (it's a submission format, not a general interchange format), but the design should not preclude import if a future need arises.
- Contest-specific data (exchange sent/received, contest ID, category, etc.) needs a place to live in the schema even outside of a specific contest export — this should be accounted for in the data model work (Section 8).

## 5. Technology Stack

### 5.1 Summary

| Layer | Choice | Notes |
|---|---|---|
| Server | Rust, tokio + axum | Single binary, small footprint; suits a Raspberry Pi in the shack for Phase 2 |
| API description | OpenAPI, generated from the server's types (e.g. via utoipa) | Language-neutral; interactive API docs served by the server |
| Real-time push | WebSocket | Per Section 3 |
| Database | SQLite via sqlx | Migrations are embedded in the server binary and applied on startup; queries are checked at run time, so building needs no database |
| Clients | Tauri (Rust shell + web frontend) | One thin binary per client app (Section 5.2) |
| Frontend | Svelte 5 + TypeScript, built with Vite; npm workspaces for the shared package | Shared package `@shacksuite/ui` (generated API types and client, helpers); components are shared once a second client needs them |
| Maps | d3-geo, drawing on a canvas, with Natural Earth coastlines bundled | Greyline, spot map, satellite ground tracks; any projection (Mercator, azimuthal equidistant) |
| Rig control | Hamlib, through its `rigctld` network protocol | CAT for the rig; the server starts and owns `rigctld`, which other programs share |
| Shared code | `shackcore` crate, generated TypeScript client, UI component library | Section 3.3 |
| CI | GitHub Actions: `cargo test`, `clippy`, `rustfmt`; frontend type-check, tests and build | Section 10 |

### 5.2 Client packaging: separate apps, shared components

Each client (Logbook, DX Cluster, Contest and so on) ships as its own thin Tauri binary, so a user who only wants the cluster app installs only that. The apps share a frontend component library and the generated API client, so common UI is built once rather than per app.

A single shell app with enable-able modules was considered and rejected: it is easier to ship, but it is not a suite of independently usable apps, which is the point of the project.

### 5.3 Why Rust and Tauri

- **Packaging:** the server is a standalone installable that any client can trigger. A single Rust binary avoids bundling a language runtime or virtual environment, which matters for non-technical users.
- **Always-on hardware service:** spot ingest, WebSocket fan-out, rig polling and rotator control run concurrently, which suits tokio's async model and a small memory footprint.
- **One frontend for desktop and browser:** Tauri frontends are web code, so the same UI can be served to a browser for Phase 2 remote-shack access rather than needing a second client implementation.
- **Mapping:** greyline, spot maps and satellite ground tracks are better served by web drawing libraries than by native widget toolkits.

### 5.4 Known risks and mitigations

- **Contributor approachability.** Rust has a steeper entry than Python, and many ham radio developers work in Python. Mitigation: the server publishes an OpenAPI description, so clients, tools and integrations can be written in any language without touching the Rust code.
- **Webview variability.** Tauri uses the operating system's webview, and WebKitGTK on Linux is the weakest for heavy map and table rendering. Mitigation: prototype a large spot table plus a map on Linux early, before committing to UI patterns.
- **No mature ADIF/Cabrillo ecosystem in Rust.** Mitigation: write the codecs once in `shackcore`. ADIF is simple enough that this is modest work. LoTW signing remains an open implementation question (see the data model document).
- **No direct reuse of PyLogger code.** Mitigation: treat it as a specification (Section 9); the geo maths, ADIF handling and lookup clients are small enough to port.

---

## 6. Phase 1 Scope: Localhost Single-User

Phase 1 delivers the full suite of applications working together on a single machine, with the Shack Server bound to `localhost` only (no network exposure).

### 6.1 In scope for Phase 1

Every client app below is a Tauri app unless noted otherwise.

| Component | Type | Responsibility |
|---|---|---|
| **Shack Server** | Background service | Owns database, schema/migrations, hardware connections (rig, rotator); exposes local API |
| **Logbook** | Client app | QSO entry/editing, log view, ADIF import/export |
| **DX Cluster** | Client app | Cluster feed connection, spot filtering/display, spot map, watchlist alerting |
| **Propagation/Greyline** | Client app (or panel) | Heat-map/greyline visualisation |
| **Station Map** | Client app (or panel) | QTH-centred map of worked/logged stations |
| **Radio (CAT) Control** | Client app, hardware access via server | Rig control/status |
| **Satellite Tracking** | Client app | Pass prediction, doppler calculation |
| **Rotator Control** | Client app, hardware access via server | Antenna pointing, driven manually or by satellite tracking |
| **WSJT-X / Digital Modes Bridge** | Standalone client app | Receives WSJT-X UDP broadcasts (decodes, QSO-logged events); talks to the Shack Server via the normal API to feed decoded activity to the cluster/spot view and auto-log QSOs |
| **Contest** | Standalone client app | Purpose-built, speed-optimised entry UI for contest operating (large-font single-line entry, auto-incrementing serials, run/S&P indicators, rate meter, in-contest dupe checking); writes to the same unified log as every other app, tagged against a specific contest instance |
| **Callsign Lookup** | Server capability, exposed via the API | HamQTH/QRZ enrichment with caching, performed by the server so credentials stay in one place and every client gets the same results |
| **Settings/Config** | Server-owned data + shared UI component | Station callsign, grid square, QTH, DB location, per-app preferences |

### 6.2 Explicitly out of scope for Phase 1

- Any network exposure of the Shack Server beyond `localhost`
- Authentication/authorization
- Multiple simultaneous logging clients against one server
- SatDump 2-way integration (noted as a future interface target, not designed yet)

### 6.3 Phase 1 first-run experience

A first-run bootstrap flow (implemented in the native Rust side of each Tauri client, and run by whichever app is launched first) should:

1. Detect whether a Shack Server is already running on `localhost`; if not, start one
2. On first database access, create the database at the current schema version
3. Prompt for core station settings (callsign, grid square, QTH) if not already configured

This avoids requiring the Logbook specifically to be installed first — any app can trigger initial setup — while the Logbook remains the natural "home" for full station configuration.

### 6.4 Contest client rationale

Contest operating is treated as a **separate client app**, not a mode within the Logbook. Contest workflows (rapid single-line entry, auto-incrementing serials, run/search-and-pounce indicators, a rate meter, in-contest dupe checking) are different enough from casual logging that combining them risks cluttering the Logbook's everyday UI with controls most users won't touch most of the time — the same reasoning that drove the rest of the suite's decomposition.

Shared mechanics (callsign validation, writing a QSO via the API, dupe checking) live once in `shackcore` and the server API, with common UI pieces in the shared component library, so this doesn't mean duplicating logic — only the UI is purpose-built per app. Dupe checking in particular is authoritative on the server, so it stays correct when several operators log at once.

Critically, both apps write to the **same unified log** (see Section 5 of the companion data model document) — an operator does not need a separate database for contesting versus casual DX chasing. Contest QSOs are simply tagged against a specific contest instance, and can be filtered out and exported as Cabrillo for that contest without disturbing the rest of the log.

For multi-operator contest use, this also means the real-time WebSocket push (Section 3) is doing real work: if operator A logs a QSO, operator B's Contest client needs to know immediately so they don't work the same station twice.

---

## 7. Phase 2 Scope (Future): Networked Multi-Operator & Remote Shack

Not designed in detail yet; captured here to make sure Phase 1 doesn't foreclose it.

- Shack Server accepts connections from other machines (LAN and/or internet)
- Authentication and authorization for remote clients
- Multiple logging clients operating against one database simultaneously (club contest use case) — requires real-time push of new QSOs/spots to all connected clients, not polling, so operators don't duplicate work
- Remote control of hardware (rig, rotator) with appropriate latency and safety considerations (e.g. preventing two clients issuing conflicting rotator commands at once)
- Secure remote access to the shack from outside the LAN
- Possible SatDump 2-way integration

---

## 8. Data Layer

### 8.1 Ownership

The Shack Server owns:
- The database file and its schema
- All schema migrations (versioned, applied automatically on server startup)
- All hardware connections

No client application opens the database or hardware directly under any circumstance, including when running entirely on one machine.

### 8.2 High-level schema areas (to be detailed in a follow-up data design pass)

- **QSOs** — the log itself
- **Spots** — DX cluster and digital-mode decode activity (may be ephemeral/short-retention rather than permanent log data)
- **Station settings** — callsign, grid square, QTH, and other shared configuration
- **Watchlist entries**
- **Contest data** — exchange sent/received, contest ID, category, and other fields needed to support Cabrillo export (see Section 4.2)
- **Schema version / migration history**

Exact table structures, field lists, and retention policy for spot data are deferred to a dedicated data-modelling session.

---

## 9. Reuse of Previous Material

Because the new stack is Rust with a web frontend, nothing from PyLogger can be reused as code; it is a working reference and specification. The following areas are the most valuable to port or consult, to be assessed individually:

- Geo/grid-square and great-circle calculation logic (`geo.py`, `map_utils.py`)
- Callsign lookup API clients (`hamqth_lookup.py`, `qrz_lookup.py`)
- Map rendering approach (base map view, cluster map, propagation map)
- ADIF import logic (`adif_import.py`)
- Performance monitoring approach, if a client-side dashboard is still wanted

A module-by-module review is planned as a follow-up to this specification, once the architecture above is confirmed. As part of that review, logic ported across should meet the documentation and style standard set out in Section 10, rather than being assumed to already meet it.

**Note:** duplicate/conflicted-copy files exist among the uploaded reference material (`cluster_view_py.backup`, `propagation_map_view__tweeds_s_conflicted_copy_2025-12-11_.py`, `watchlist__Shed_s_conflicted_copy_2026-01-28_.json`) and must be reconciled before this review begins, to avoid working from a stale version by mistake.

---

## 10. Open Source & Contribution Standards

Shack Suite is intended to be open-sourced on GitHub once an initial working form exists. This is treated as a first-class constraint on how the project is built, not a later cleanup pass:

- **Prefer standard, well-known approaches** over bespoke ones wherever a reasonable standard exists (protocol choices, project layout, dependency choices), so the codebase is approachable to ham-radio developers who haven't seen it before
- **Documentation as a deliverable, not an afterthought** — each app and the server should carry enough documentation (setup, architecture, how to run it locally, how its API works) for an external contributor to get oriented without asking the maintainer
- **Consistent code style and structure** across apps, since multiple contributors working on different apps in the suite will need to move between them
- **Language-neutral API** — the server publishes an OpenAPI description, so contributors who prefer another language (for example Python) can write clients, tools and integrations without touching the Rust code
- Specific open-source mechanics: license is **GPL-3.0-only**; CI is **GitHub Actions** running tests and linting on every PR, using `cargo test`, `clippy` and `rustfmt` for the Rust code (plus `svelte-check`, `vitest` and a production build for the frontend); a `CONTRIBUTING.md` covering PR/issue conventions is still to be written but the tooling choice is settled

---

## 11. Open Questions

These are known gaps to resolve in follow-up sessions:

1. ~~Server technology~~ — **Resolved:** Rust (tokio + axum), revised from the earlier FastAPI/Python choice; see Section 5
2. ~~Client technology~~ — **Resolved:** Tauri with a web frontend, as separate thin apps sharing a component library (Section 5.2). Browser access for Phase 2 can reuse the same frontend
3. ~~API protocol design~~ — **Resolved:** REST endpoints for request/response operations, plus a WebSocket channel for real-time push; versioned via a URL prefix (`/api/v1/`)
4. ~~Packaging/installation~~ — **Resolved:** the Shack Server is a standalone installable component; any client app's first-run flow can detect it, prompt to install it, or connect to an existing one
5. **Database schema detail** — *mostly done:* QSOs, Station Settings and a minimal Contests table (migration 0001), Spots and their retention (0003) and sync credentials (0006), with sqlx handling migration tracking. Still to do: the Watchlist and the remaining Contests columns
6. ~~WSJT-X bridge placement~~ — **Resolved:** a standalone client app that listens for WSJT-X UDP broadcasts and talks to the Shack Server via the normal API, consistent with every other integration in the suite
7. **Satellite tracking data sources** — TLE sources, update frequency, offline behaviour
8. ~~Open-source license~~ — **Resolved:** GPL-3.0-only
9. ~~Contribution process~~ — **Resolved:** GitHub Actions for CI (`cargo test`, `clippy`, `rustfmt`; frontend checks to follow), plus a `CONTRIBUTING.md` covering PR/issue conventions
10. ~~Frontend framework~~ — **Resolved:** Svelte 5 with TypeScript and Vite, in an npm workspace (`frontend/shack-ui` shared, `clients/logbook` the first client). The map library is a separate choice (item 12)
11. ~~SQLite access crate~~ — **Resolved:** sqlx, which also provides the migration runner
12. ~~Map library~~ — **Resolved:** d3-geo, drawing on a canvas, with Natural Earth coastlines (public domain) bundled through the `world-atlas` package. It needs no tile server or internet connection, carries no attribution or licence terms, and can show any projection, including an azimuthal equidistant map centred on the station. Street-level detail is not needed; a tiled map (MapLibre GL or Leaflet) can be added later for a view that does need it, such as a local map of worked stations
13. **Rig and rotator control approach** — *rigs resolved:* Hamlib, through its `rigctld` network protocol rather than by linking its C library or writing drivers. Hamlib covers hundreds of rigs (including the Yaesu FT-857 and Elecraft K2 used for testing) on every platform; OmniRig is Windows-only and could be an optional extra later. The Shack Server owns the rig, as Section 3.1 requires, by starting `rigctld` itself (or using one the operator runs); `rigctld` already serves several clients and takes turns between them, so a digital-mode program (WS, WSJT-X and their clones) set to Hamlib's "NET rigctl" at the same address shares the rig with the server instead of competing for the serial port. (An earlier idea, a rigctld-compatible port of the server's own, would have meant re-implementing that protocol for no gain.) Rigs that don't announce changes (the FT-857) are polled about once a second. Rotators are expected to follow the same approach through `rotctld`; to be confirmed when that work starts

---

## 12. Next Steps

1. Review and confirm this specification, including the new Section 5
2. Resolve the Section 11 open questions (5, 7 and the rotator half of 13) sufficiently to begin technical design
3. Reconcile duplicate/conflicted files in the reference material
4. Review the PyLogger codebase module by module as a reference and specification for porting
5. Produce DDL and migrations from the data model document
6. Produce an API design document for Shack Server ↔ client communication, OpenAPI-first
7. Build a first spike: monorepo scaffold, server skeleton and one Tauri client, including an early Linux webview test with a large spot table and a map
