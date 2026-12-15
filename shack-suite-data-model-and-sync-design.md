# Shack Suite: Data Model & External Sync Design

**Status:** Draft for review
**Companion to:** `shack-suite-project-specification.md`
**Scope:** Schema design for data owned by the Shack Server, and the design of QSO synchronisation with external logging services (QRZ.com, ARRL LoTW, ClubLog, eQSL)

---

## 1. Design Principles

- **The Shack Server is the sole owner of this schema.** No client application accesses these tables directly; all access goes through the server's API (see Section 3.1 of the project specification).
- **Lean on ADIF conventions wherever possible**, rather than inventing bespoke field names or semantics. ADIF already defines standard fields for QSL/upload tracking with LoTW, ClubLog, QRZ, and eQSL — reusing these keeps exports interoperable with the wider ham radio software ecosystem and avoids reinventing a sync model from scratch.
- **Anything Shack Suite needs that ADIF doesn't cover** (e.g. which client created a record, internal sync bookkeeping) is stored under a namespaced custom-field convention (`APP_SHACKSUITE_*`) so plain ADIF consumers can safely ignore it, while Shack Suite's own ADIF export/import can round-trip it fully.
- **Derived/computed values are not stored.** For example, "already worked this callsign on this band/mode" is computed at query time by joining Spots against QSOs — never cached as a stored flag that could go stale.

---

## 2. QSO Table

The core of the logbook. Field groups below map to the discussion that produced them.

### 2.1 Core QSO facts
| Field | Notes |
|---|---|
| `id` | Primary key |
| `callsign` | Worked station |
| `band` | |
| `freq` | |
| `mode` | |
| `submode` | |
| `qso_date` | |
| `time_on` | |
| `time_off` | |
| `rst_sent` | |
| `rst_rcvd` | |
| `tx_power` | |

### 2.2 Station/operator context
Needed to support the Phase 2 multi-operator contest use case, where several people log against one station.

| Field | Notes |
|---|---|
| `operator_callsign` | Who was actually operating for this QSO |
| `station_callsign` | The station's callsign (may differ from operator in club settings) |
| `my_gridsquare` | |
| `my_state` | |
| `my_country` | |

### 2.3 Contact enrichment
Populated from callsign lookup services (HamQTH/QRZ) at log time.

| Field | Notes |
|---|---|
| `name` | |
| `qth` | |
| `grid` | |
| `country` | |
| `dxcc` | |
| `continent` | |
| `state` | |
| `county` | |
| `iota` | |
| `sota_ref` | |
| `pota_ref` | |

### 2.4 Satellite / digital-mode specifics
| Field | Notes |
|---|---|
| `sat_name` | Null for terrestrial QSOs |
| `sat_mode` | |
| `propagation_mode` | |

### 2.5 Contest fields
Supports Cabrillo export; also usable for general contest-style logging outside a formal contest. `contest_id` links to the Contests table (Section 5) rather than being a free-text tag — this is what lets contest QSOs live in the same unified log as casual DX QSOs while still being cleanly separable per contest instance.

| Field | Notes |
|---|---|
| `contest_id` | Foreign key to Contests table; null for non-contest QSOs |
| `srx` | Serial received |
| `stx` | Serial sent |
| `exchange_sent` | |
| `exchange_rcvd` | |

### 2.6 External sync / confirmation status
One group per external service, following ADIF's existing conventions for each. All four services confirmed in scope: **QRZ.com Logbook, ARRL LoTW, ClubLog, eQSL.**

| Field | Notes |
|---|---|
| `qsl_sent`, `qsl_rcvd`, `qsl_sent_date`, `qsl_rcvd_date` | Paper QSL |
| `lotw_qsl_sent`, `lotw_qsl_rcvd`, `lotw_sent_date`, `lotw_rcvd_date` | See Section 4.1 — LoTW requires certificate-based signing, distinct from the other three |
| `clublog_upload_status`, `clublog_upload_date` | |
| `qrz_upload_status`, `qrz_upload_date` | |
| `eqsl_qsl_sent`, `eqsl_qsl_rcvd`, `eqsl_sent_date`, `eqsl_rcvd_date` | |

### 2.7 Shack Suite metadata
Namespaced as `APP_SHACKSUITE_*` on ADIF export/import.

| Field | Notes |
|---|---|
| `source` | `manual` / `cluster` / `wsjtx_bridge` / `satellite` |
| `created_by_client` | Which client app created the record — useful for debugging in a multi-client setup |
| `created_at` | |
| `updated_at` | |

---

## 3. External Sync Design

### 3.1 Where sync logic lives

Sync runs as a **background responsibility of the Shack Server**, not a separate app. The server is the only process with database access, so it's the natural place to push new QSOs out to external services and pull back confirmation updates on a schedule (and/or on demand, triggered by a client via the API — e.g. a "Sync now" button in the Logbook app).

### 3.2 Sync direction

Both directions are in scope for v1:
- **Push:** new/updated QSOs sent to each configured external service
- **Pull:** confirmation status retrieved from each service and written back into the QSO record's sync fields (Section 2.6)

### 3.3 Credential storage

Sync requires storing sensitive credentials per service: API keys (QRZ, ClubLog), username/password (eQSL), and a signing certificate (LoTW). These are stored **encrypted at rest in the database, keyed to a locally-stored machine key** — not in plain text, and not relying on an external secrets service. *Implemented for QRZ in migration 0006; see Section 12.6.*

Proposed table:

| Field | Notes |
|---|---|
| `id` | |
| `service` | `qrz` / `lotw` / `clublog` / `eqsl` |
| `credential_blob` | Encrypted payload (API key, password, or certificate + password, depending on service) |
| `enabled` | |
| `last_sync_at` | |
| `last_sync_status` | |
| `last_error` | |

### 3.4 Sync engine architecture

To keep the open-source codebase approachable, each external service should be implemented as a **self-contained sync provider module** (e.g. `sync/qrz.rs`, `sync/lotw.rs`, `sync/clublog.rs`, `sync/eqsl.rs` in the Rust server) behind a common interface (a Rust trait with `push` and `pull_confirmations` operations), run as background tasks on the server's async runtime. This makes it straightforward for a future contributor to add a fifth service (e.g. HRDLog) without touching the other three.

---

## 4. Notable Caveats

### 4.1 LoTW is not like the other three

QRZ, ClubLog, and eQSL all sync over HTTPS using an API key or username/password — a fairly standard integration in each case. **LoTW requires QSOs to be cryptographically signed** using the operator's TQSL certificate before upload, via ARRL's TQSL tooling (or a reimplementation of its signing process). This is a meaningfully larger piece of work than the other three integrations and involves certificate storage/management, not just a credential string.

**Implication for sequencing:** LoTW support will likely land after QRZ/ClubLog/eQSL, even though all four are "in scope," simply because of the extra signing complexity. This isn't a decision that needs to be made now — just a heads-up for whenever implementation sequencing is planned.

---

## 5. Contests Table

Introduced to support the Contest client (a separate app from the Logbook — see the companion project specification, Section 6.4) and to allow **one unified log** to hold both casual DX QSOs and contest QSOs, with contest entries cleanly separable for Cabrillo export.

| Field | Notes |
|---|---|
| `id` | Primary key — referenced by `qso.contest_id` |
| `contest_name` | e.g. "CQ WW SSB" |
| `instance_label` | e.g. "CQ WW SSB 2026" — distinguishes this year's running from others logged in the same table |
| `start_date` / `end_date` | |
| `exchange_format_sent` / `exchange_format_rcvd` | Describes the shape of the exchange for this contest (contests vary widely here — see Section 10) |
| `category_operator`, `category_band`, `category_power`, `category_mode`, `category_station`, `category_transmitter`, `category_overlay`, `category_assisted` | Cabrillo header fields |
| `club` | Cabrillo header field |
| `created_at` | |

**Cabrillo export** for a given contest is then simply: all QSOs where `contest_id` matches the chosen contest instance, combined with that contest's header data from this table, formatted as Cabrillo. No separate contest database or manual sorting of entries required — exactly the "one log, flag the entries" approach requested.

---

## 6. Spots Table

A change from the previous PyLogger design: spots were previously held only in an in-memory, per-client TTL cache and never persisted. With the server-owned, multi-client architecture, spots now need to be **persisted centrally** so that:
- A client connecting mid-session can see recent spot history rather than starting from nothing
- All connected clients (e.g. multiple contest operators) see the same live feed

| Field | Notes |
|---|---|
| `id` | |
| `source` | `cluster` / `wsjtx` / `manual` |
| `spotter_callsign` | Null for WSJT-X decodes |
| `dx_callsign` | The spotted station |
| `freq_khz` | |
| `band` | |
| `mode` | |
| `comment` | Raw spot text or decode message |
| `snr` | WSJT-X decodes only |
| `spot_time` | Time the spot/decode occurred |
| `received_at` | Time the server received it |
| `grid` | The locator at the end of a spot line. Nodes put the **spotter's** locator there (DXSpider's `set/dxgrid`), so the API returns it as `spotter_grid` and it is not used as the spotted station's position or grid |
| `dxcc` / `country` | Cached from a callsign lookup, to avoid repeat lookups for the same callsign |

**Retention policy:** time-based purge — spots older than a configurable number of hours are deleted. (Default value TBD — a follow-up decision, not blocking the schema design.)

**Not stored:** "already worked this callsign on this band/mode" — computed at query time by joining against the QSO table.

---

## 7. Station Settings Table

A single profile per server instance is sufficient for Phase 1 (no support yet for multiple station profiles, e.g. portable or Field Day setups — noted as a possible future enhancement, not designed now).

| Field | Notes |
|---|---|
| `callsign` | Default/home station callsign |
| `grid_square` | |
| `qth` | |
| `country` / `dxcc` | |
| `timezone` | |
| `station_name` | Friendly label |

---

## 8. Watchlist Table

Shared, server-wide — all connected operators see the same watchlist rather than maintaining individual lists. Fits naturally with the club/multi-operator use case.

| Field | Notes |
|---|---|
| `id` | |
| `pattern` | A callsign, prefix, or DXCC entity |
| `pattern_type` | e.g. `callsign` / `prefix` / `dxcc` (exact enum TBD) |
| `label` | User note, e.g. "Needed for DXCC" |
| `enabled` | |
| `created_at` | |
| `last_matched_at` | |

---

## 9. Schema Version Table

Trivial but necessary — tracks the currently-applied schema version and migration history, since the Shack Server applies migrations automatically on startup.

| Field | Notes |
|---|---|
| `version` | |
| `applied_at` | |
| `description` | |

**Implementation:** sqlx's built-in `_sqlx_migrations` table (version, description, applied time, success flag and checksum) fills this role, so no custom table is needed.

---

## 10. Still Open

Small, non-blocking items to settle before or during implementation:

1. ~~Exact field types for each column~~ — **resolved** for QSOs, Station Settings and Contests by migration 0001, Spots by 0003 and sync credentials by 0006 (see Section 12); still open for the Watchlist
2. ~~Default spot retention window~~ — settled: 24 hours, configurable per install (1 to 168).
3. Full enum of `pattern_type` values for the Watchlist table
4. Exact contest exchange field structure — different contests have different exchange formats, which may need a more flexible (e.g. key/value) structure rather than fixed `exchange_sent`/`exchange_rcvd` columns
5. LoTW signing implementation approach — shell out to TQSL vs. reimplement signing (a technical design task in its own right)

---

## 11. Next Steps

1. Review and confirm this design (noted: to be reviewed after a break, per current session)
2. Resolve Section 10 items sufficiently to write actual DDL/migrations
3. Proceed to the module-by-module review of the PyLogger codebase, now that both the project specification and this data model exist to assess it against. Because the new stack is Rust with a web frontend, PyLogger serves as a reference and specification for porting rather than a source of reusable code

---

## 12. Implementation status

Migration `0001_initial_schema.sql` (in `crates/shack-server/migrations/`) implements the QSO table, Station Settings and a minimal Contests table. Decisions taken while writing the DDL:

- **Strict typing:** every table is a SQLite `STRICT` table, so column types are enforced.
- **Dates and units:** dates and times are ISO 8601 text in UTC (`YYYY-MM-DD`, `HH:MM:SS`), converted to and from ADIF's compact forms on import and export. `freq` is in MHz, `tx_power` in watts, and the DXCC entity is an integer.
- **Required columns:** `callsign`, `mode`, `qso_date` and `time_on`. `band` and `freq` are both optional in the database; the rule that one of them must be present is enforced by validation in `shackcore` (when a QSO is created through the API and when an ADIF file is imported), not by the database, so the schema can still hold imperfect historical data.
- **Status columns:** the QSL and upload status columns hold ADIF enumeration codes and are validated in `shackcore` (as a single upper-case letter) rather than by `CHECK` constraints, so the allowed values can change without rebuilding the table. The meaning of each letter per service is not yet enforced.
- **`updated_at`:** maintained by a trigger, unless the caller sets it explicitly (needed when restoring from a backup).
- **Station Settings** is a singleton: only `id = 1` is allowed.
- **Contests** holds only the id, name, instance label, dates and creation time for now. The Cabrillo category and club columns, and the contest exchange format (Section 10, item 4), follow in later migrations, since adding columns is cheap in SQLite.
- **Indexes:** log ordering (`qso_date`, `time_on`), worked-before lookups (`callsign`, `band`, `mode`), and `contest_id` for Cabrillo export.

Migration `0002_comment_notes_extra_fields.sql` adds `comment`, `notes`, `qso_date_off` and the `extra_fields` catch-all described in 12.1.

Migration `0003_spots_and_cluster.sql` adds the `spots` table (Section 6) and a singleton `cluster_settings` table; see 12.2. Migration `0004_dxcc_data.sql` stores the loaded Country Files text (12.3), and `0005_wsjtx_settings.sql` holds the WSJT-X listener settings (12.5). `0006_qrz.sql` is described in 12.6, `0007_pskreporter.sql` (a singleton on/off switch) in 12.7, `0008_rig.sql` in 12.8, `0009_awards.sql` in 12.9, `0010_refresh_qrz_lookups.sql` (which empties the saved QRZ answers once) and `0011_qrz_automation.sql` in 12.6 and 12.10, `0012_watchlist.sql` in 12.11, `0013_propagation.sql` in 12.13, and `0014_wsjtx_control.sql` in 12.5.

### 12.1 API and ADIF (first implementation)

Endpoints under `/api/v1` (the OpenAPI document at `/api/v1/openapi.json` is authoritative):

| Endpoint | Purpose |
|---|---|
| `GET`, `PUT /station` | Read or replace the single station settings row |
| `POST /qsos` | Add a QSO (validated and normalised; 400 with a message if invalid) |
| `GET /qsos?limit&offset&call&band&mode&from&to&country&confirmed&q` | Page through the log, newest first (default 100, maximum 1000), optionally filtered: callsign pattern (`*`, `?`, else prefix), comma-separated bands and modes (mode matches mode or submode), a date range, country text, confirmed or not (by the award settings' sources, 12.9), and text in callsign, name, QTH, grid, state, comment, notes, country or references. `total` counts the matches, `log_total` the whole log |
| `GET /qsos/{id}` | Fetch one QSO |
| `POST /adif/import?mode&dry_run&time_tolerance_minutes` | Import an `.adi` file (body is the file); returns an import report. `mode` is `merge` (default), `overwrite` or `skip`; `dry_run=true` reports without changing anything |
| `GET /adif/export` | Download the whole log as ADIF |
| `PATCH`, `DELETE /qsos/{id}` | Change some fields of a QSO; delete a QSO |
| `PUT /dxcc/cty`, `GET /dxcc`, `GET /dxcc/lookup` | Load Country Files data; whether it is loaded; the entity of a callsign |
| `GET`, `PUT /wsjtx/settings`, `GET /wsjtx/status`, `GET /wsjtx/decodes` | The WSJT-X listener, the link to WSJT-X, and recent decodes |
| `GET`, `PUT /cluster/settings` | The DX cluster node, login callsign, login commands and spot retention |
| `GET /cluster/status`, `POST /cluster/connect`, `POST /cluster/disconnect` | State of, and control over, the server's cluster connection |
| `POST /cluster/command` | Send a command such as `sh/dx 10` to the node (409 if not connected) |
| `GET /spots?band&mode&call&max_age_minutes&limit` | Recent spots, newest first, each marked with what the log already holds |
| `GET /log/stations?band&mode&limit` | The log summarised by callsign, each with a position, for the map |
| `POST /wsjtx/call` | Ask WSJT-X to call a station it has decoded (12.5) |
| `POST /wsjtx/halt` | Ask WSJT-X to stop transmitting, at once or after this transmission (12.5) |
| `GET`, `PUT /qrz/settings`, `POST /qrz/test`, `GET /lookup/{call}`, `GET`, `POST /qrz/sync`, `POST /qrz/sync/retry` | QRZ.com settings, lookups and logbook upload (12.6) |
| `GET`, `PUT /pskreporter/settings`, `GET /pskreporter/status`, `GET /pskreporter/reports?max_age_minutes` | PSK Reporter's live feed of reports of this station (12.7) |
| `GET /qrz/jobs`, `PUT /qrz/automation`, `POST /qrz/country-fix`, `POST /qrz/country-fix/cancel`, `POST /qrz/confirmations` | Background QRZ work: automatic lookups, confirmation downloads, the country fix (12.10) |
| `GET`, `PUT /watchlist` | The watch list (12.11) |
| `GET /awards/map?band&mode` | Entities, zones, states, squares, subsquares and islands worked and confirmed, for shading the map (12.12) |
| `GET /stations/{call}/check?band&mode&grid` | A callsign against the log: standing, entity, slots and earlier QSOs (12.12) |
| `GET`, `PUT /awards/settings` | Which awards spots and decodes are checked against, and which confirmations count (12.9) |
| `GET`, `PUT /rig/settings`, `GET /rig/state`, `GET /rig/models`, `POST /rig/tune`, `POST /rig/mode`, `POST /rig/ptt` | Rig control through Hamlib's rigctld (12.8) |
| `GET /events` | Live server-sent events: `cluster_status`, `spot`, `cluster_line`, `wsjtx_status`, `wsjtx_decode`, `wsjtx_clear`, `qso_logged`, `qso_updated`, `log_changed`, `psk_status`, `psk_report`, `rig_state`, `solar` |

Behaviour worth knowing:

- **Validation** lives in `shackcore` and is shared by the API and the importer. Continent codes are the ADIF ones (`AF AN AS EU NA OC SA`). Callsigns are upper-cased; grids are normalised to `IO91wm`; dates are calendar-checked; times become `HH:MM:SS`; bands are lower-cased. The API is strict (any invalid field is an error). The importer is lenient: an invalid optional field is dropped with a warning, but a record without a callsign, mode, date, time or band/frequency is skipped and reported.
- **One field table** in `shackcore::adif` maps ADIF names to QSO fields for both import and export, and a test checks it covers every column.
- **Matching and merging:** an imported QSO matches one already in the log when the callsign and mode are equal, the bands are equal (or either has none), and the start times are within a tolerance (default 5 minutes, 0 to 60, handles midnight). Matching is one-to-one: only QSOs that were in the log before the import can match, and each is claimed by at most one incoming record, so two real QSOs a minute apart in one file stay two, and re-importing a file changes nothing. What happens to a match depends on the mode:
  - `merge` (default, "update"): fills fields the log lacks and applies confirmations; never replaces a value already there. QSL, LoTW, eQSL, Club Log and QRZ status letters are taken from the import, except that a confirmed `Y` or `V` is never downgraded. Confirmation and upload dates follow the service. `extra_fields` gain new names only.
  - `overwrite`: imported values replace existing ones.
  - `skip`: matches are left untouched and counted as already in the log.
  In every mode callsign, date, time, mode, source and the originating client never change. This is how data from online logbooks reaches the shack database, and the rules live in `shackcore::merge` so the later direct sync with QRZ, LoTW, Club Log and eQSL can reuse them. The report gives added, updated, unchanged and skipped counts and the number of QSOs changed per field.
- **Atomic:** an import runs in one transaction. A malformed file (or a database error) imports nothing; individual unusable records are skipped and listed in the report (the first 200 messages are kept).
- **Lossless import:** `qsos.extra_fields` (migration 0002) holds a JSON object of ADIF field name to value for everything the program doesn't use yet, plus the original text of any mapped value that failed validation. It is written back on export. Only file-level header fields (`ADIF_VER`, `PROGRAMID`, `PROGRAMVERSION`, `CREATED_TIMESTAMP`, `USERDEFn`) are dropped. A field is promoted to a real column when a feature needs it (`comment`, `notes` and `qso_date_off` already have been). The import report lists the preserved fields with counts.
- **Round trip:** exports carry the record's creation and update times in `APP_SHACKSUITE_CREATED_AT` and `APP_SHACKSUITE_UPDATED_AT`, plus `APP_SHACKSUITE_SOURCE` and `APP_SHACKSUITE_CLIENT`, so exporting and re-importing into an empty log reproduces the records exactly. Other programs ignore these fields.

Known gaps, to be addressed later:

- `CONTEST_ID` is not mapped (a contest is a `contests` row an ADIF file cannot identify). Like every other ADIF field the program doesn't use yet, it is kept in `extra_fields` (see below), so contest membership still isn't lost; Cabrillo export is a separate feature.
- Band is not derived from frequency, so a QSO logged with only a frequency exports without `BAND`.
- ADIF field lengths are read as bytes, but if that doesn't land on the next tag they are tried as characters, because QRZ and some other programs count characters (which differs for accented and non-Latin text). Values that aren't valid UTF-8 are read as Windows-1252, since real files mix both. Exports use UTF-8 with byte lengths.
- Browser requests are accepted only from the desktop client's origins (Tauri's webview and the Vite dev server on port 1420), so a web page you happen to visit cannot read or change the log through localhost. Requests with no `Origin` header, such as curl or native clients, are unaffected. This is a stopgap until Phase 2 authentication.

### 12.2 DX cluster and spots (first implementation)

The Shack Server, not the client, holds the telnet connection to the cluster node (`crates/shack-server/src/cluster.rs`). A client only asks it to connect, disconnect or send a command, and receives spots through the event stream. This is what lets several clients, or a client on another machine, share one feed, and it keeps the connection up when a client is closed.

- **Connection:** one background task logs in (it answers a prompt with or without a trailing newline, and sends the callsign anyway after 5 seconds if no prompt is recognised), sends the configured login commands, and refuses telnet option negotiation. If the node drops the connection or cannot be reached, the server retries after 5 seconds, doubling up to a minute, until the user disconnects. A quiet connection is nudged every 5 minutes so a dead one is noticed. "Connect automatically" starts it when the server starts.
- **Login callsign:** the cluster setting if given (it may carry an SSID such as `-2`), otherwise the station callsign.
- **Spots:** parsed in `shackcore::spot` from `DX de SPOTTER: freq call comment HHMMZ [grid]`. The band comes from the frequency. The mode is read from the comment (FT8, CW, USB meaning SSB and so on), falling back to the FT8/FT4 calling frequencies, and is left empty when it can't be told, which is common; it is never guessed beyond that. Spots carry only `HHMM`, so the date is today's UTC date, or yesterday's if that would put the spot more than ten minutes in the future.
- **De-duplication:** a unique index on callsign, spotter, frequency and spot time means a node replaying history after a reconnect stores nothing twice, and only new spots are announced.
- **Retention:** spots older than `retention_hours` (default 24, at most 168) are purged when a connection starts and after every 200 new spots.
- **Worked before** is not stored; it is computed on every read from the `qsos` table (callsign; callsign and band; callsign, band and mode). It compares the callsign exactly, so `G4ABC/P` and `G4ABC` are different stations, and it compares the mode name as written, so a spot's `FT4` does not match a QSO logged as `MFSK` with submode `FT4`. The spot's status (ATNO, new band and so on) is described in 12.3.
- **Event stream:** `GET /events` is a server-sent-events stream (a plain HTTP response, so it works through the same origin check as the rest of the API). It begins with the current `cluster_status`, then sends `spot` and `cluster_line` events as they happen. The same stream carries the WSJT-X events (`wsjtx_status`, `wsjtx_decode`, `wsjtx_clear`), `qso_logged` (with the QSO's id), `qso_updated` when the server changes a QSO by itself, the PSK Reporter events (`psk_status`, `psk_report`), `rig_state`, and `solar` when NOAA's indices change.

### 12.3 DXCC entities and spot status

The user loads a Country Files file (`cty.dat` or `cty.csv`, for example Big CTY from country-files.com) with `PUT /dxcc/cty`; the server stores the text (`dxcc_data`) and parses it with `shackcore::dxcc`. Lookup tries exact callsigns first, then the longest matching prefix, and understands portable forms (`G4ABC/P`, `VP8/G4ABC`). Only `cty.csv` carries the ADIF DXCC number; the primary prefix identifies an entity either way. Entries marked `*` (WAE-only areas) are not DXCC entities and never produce ATNO.

Each spot, and each CQ decode from WSJT-X, gets a status computed against the log when it is read (not stored). The first that applies wins: **ATNO** (entity never worked), **New band** (entity not worked on this band), **New mode** (entity not worked in this mode group: CW, phone or digital, as DXCC counts them), **New call** (station not in the log), **Worked**, **Confirmed** (a QSO with the station is confirmed by one of the sources chosen in the award settings, 12.9). Without DXCC data the same rules apply to the callsign itself, so there is no ATNO and no country. The entity is found by running each logged callsign through the table, so a QSO's own `dxcc` and `country` fields are not used for this. A WAE-only area counts for the DXCC entity it belongs to (`DxccTable::dxcc_lookup`: matched by ADIF number in `cty.csv`, or from a short built-in list for `cty.dat`), so Sicily counts for Italy and Shetland for Scotland; before 5 December 2026 such QSOs counted for no entity at all. The worked-entity index is cached and rebuilt when the log or the table changes. Those sources are LoTW and paper QSL by default, optionally eQSL and QRZ. The same index also gives each station its award needs and tier (12.9).

### 12.4 Editing QSOs

`PATCH /qsos/{id}` takes a JSON object of only the fields to change; a field set to `null` is cleared. The result is merged with the stored QSO and validated as a whole (callsign, mode, date, time and band or frequency stay required), and nothing changes if it is refused. Unknown fields are rejected. `DELETE /qsos/{id}` removes a QSO. The Logbook sends only what the operator actually changed, so fields its form doesn't show (confirmations, extra fields) are never disturbed. Not yet done: a duplicate warning and an undo.

### 12.5 WSJT-X

The server listens for WSJT-X's UDP messages (`crates/shack-server/src/wsjtx.rs`, protocol in `shackcore::wsjtx`), by default on `127.0.0.1:2237`, set with `GET`/`PUT /wsjtx/settings` and applied at once. A port already in use is reported, not fatal, and retried every ten seconds.

- **Logged QSOs:** WSJT-X sends a "QSO logged" message followed by an ADIF record. The ADIF record is imported with the normal merge rules (tagged `APP_SHACKSUITE_SOURCE=wsjtx`), so a contact also logged by hand, or sent twice, is merged rather than duplicated. If no ADIF record follows within 1.5 seconds, one is built from the QSO message (FT4 is written as `MFSK` with submode `FT4`, as ADIF wants). A `qso_logged` event tells clients, which refresh their log.
- **Status and decodes:** the latest status (dial frequency, mode, the station being worked, the message being sent) is held and pushed as `wsjtx_status`; decodes are pushed as `wsjtx_decode` and the last 300 are kept for clients that connect later (`GET /wsjtx/decodes`). A CQ decode carries the caller's status against the log (12.3) and country.
- **Connected** means a message in the last 40 seconds and no "close" message.
- **Calls to this station:** each decode carries `to_me`: the message is addressed to this station (its first callsign, brackets removed, equals WSJT-X's *My Call* from the latest status, or the station callsign until a status has arrived) and wasn't sent by it. The Logbook raises an alert (a band on every screen, a sound, a pulsing ring on the map) for each new caller, not for the station already being worked (WSJT-X's DX Call), and forgets a caller two minutes after its last call. While WSJT-X has a DX Call, the map draws a bold, animated path to it (still for reduced motion).
- **Security:** the default accepts only this computer. Listening on another address lets anything on that network add QSOs, because the protocol has no authentication; the settings screen says so.
- **Every station heard:** each decode carries the station that sent it (`heard`), worked out from the standard message forms (CQ, reply, report, sign-off), with its locator from that message or remembered from an earlier one, its position, status and country. The older `status` and `country` fields stay CQ-only.
- **Calling a station:** `POST /wsjtx/call` with a callsign sends WSJT-X's "Reply" message, which is exactly a double-click on that decode in its Band Activity window. The server answers a CQ from the station heard in the last two minutes if there is one, otherwise its latest message, and sends every field back unchanged (WSJT-X matches on all of them, including the exact time, which for FT4 falls on half seconds), to the address WSJT-X sends from. WSJT-X acts only if *Accept UDP requests* is ticked in its Reporting settings, and starts transmitting by itself only for a CQ or QRZ; other messages are set up for the operator to send. It doesn't confirm, so the Logbook says what it asked for and how to enable it. Tested with WS (formerly WSJT-X Improved), which keeps the protocol.
- **Stopping a transmission:** `POST /wsjtx/halt` sends the Halt Tx message (type 8) to every WSJT-X instance heard from: `auto_tx_only` false stops at once and turns Enable Tx off (the default), `{"after_this_one": true}` sends it true, turning only Enable Tx off. The Logbook shows Stop TX wherever WSJT-X's transmit state is shown (status strip, top bar, the map's Working label) while it transmits or has Tx enabled.
- **More control** (all need *Accept UDP requests*; datagrams built in `shackcore::wsjtx`): `POST /wsjtx/configure {mode, dx_call, dx_grid, rx_df, generate_messages}` sends Configure (type 15; empty text and `u32::MAX` mean no change), which the Logbook uses to set WSJT-X up from an FT8/FT4 spot (the radio to the usual dial frequency, Rx DF the spot's offset). `0014_wsjtx_control.sql` adds `highlight` (JSON kinds: `dxcc`, `dxcc_unconfirmed`, `slot`, `award`, `watch`) and `send_locator` to `wsjtx_settings`. Each heard station of a chosen kind gets Highlight Callsign (type 13, `QColor` as spec, alpha, r, g, b, pad in 16 bits; an invalid colour cancels) in the colours of `highlight_for`; a highlight changes with the station's tier, is cancelled when not heard for 10 minutes or its kind is unticked, and at most 90 are kept (oldest heard dropped). With `send_locator`, a status whose locator doesn't start with the station's grid square (cut to six) gets Location (type 11), again after 60 s if WSJT-X doesn't take it, and after WSJT-X closes. WSJT-X's *DX Call* can't be emptied through the protocol, so the Logbook's Clear ignores that DX call until it changes. The Logbook can set the station's grid square from the computer's position (Geolocation API), once or followed (per computer). No CQ control: Free Text (type 9) with *Send* only selects the message, as WSJT-X's *Now* button does; no message turns *Enable Tx* on, and keystroke automation was judged too fragile, so CQ is called from WSJT-X itself.
- **Not yet done:** multicast, and several WSJT-X instances at once (the latest status wins).

### 12.6 QRZ.com

Migration `0006_qrz.sql` adds `sync_credentials` (Section 3.3), `callsign_lookups` and `sync_failures`, and a trigger for the QRZ upload status. The server code is `crates/shack-server/src/qrz.rs`; the network-free parts (reading QRZ's replies, the record uploaded) are `shackcore::qrz`, tested on their own.

- **Credentials:** one row per service. The username is plain; the password and API key are one JSON object sealed with ChaCha20-Poly1305 under a 32-byte machine key in `machine.key` next to the database (created on first run, readable only by the user where the platform allows). A copy of the database alone reveals nothing; someone with both files, or running as the user, can read them. The API never returns secrets, only whether they are set; leaving one out of an update keeps it, an empty string removes it. A secret sealed on another computer reads as not set, so the user is asked again.
- **Lookups:** `GET /lookup/{call}` uses QRZ's XML data service: log in for a session key, then ask for the callsign; an expired session is renewed once. The country is QRZ's `land` (the DXCC country of the callsign), falling back to `country`, which is the QSL mailing address's country; until 5 December 2026 it was the other way round, which gave DXpeditions and stations with managers abroad (5W1SA as Japan, KH6 as United States) the wrong country, so migration 0010 empties the saved answers. Answers are kept for 30 days in `callsign_lookups`, and an older answer is returned with `stale: true` when QRZ can't be reached. Without an XML subscription QRZ returns only names and countries; the settings test says so. The Logbook's New QSO form looks the callsign up when typing pauses and fills name, QTH, grid and country, but only fields that are empty or were filled by an earlier lookup. A QSO logged by WSJT-X is completed the same way by the server itself: on `qso_logged` it looks the callsign up and fills name, QTH, grid and country where they are still empty (one `UPDATE` that sets a column only if it is empty, so nothing WSJT-X or the operator recorded is replaced), then sends `qso_updated`. This happens whether or not a client is open, and before the upload that follows 20 seconds later. In the Log, a QSO's **Look up on QRZ** compares it with QRZ field by field (name, QTH, grid, state, country, DXCC, IOTA): empty fields are filled and the operator chooses where the two disagree.
- **Upload:** the QRZ Logbook API, one QSO per request, following ADIF's `QRZCOM_QSO_UPLOAD_STATUS`. QSOs with no status (new) or `M` are sent; `M` with `OPTION=REPLACE`. A trigger sets `Y` to `M` when what a QSO says (callsign, band, frequency, mode, date, times, reports, power, station and operator, name, QTH, grid, comment) changes after upload; setting the status or filling in confirmations doesn't. Only QSOs on or after `upload_since` go, which is set to the day upload is first switched on unless the user picks a date, so a whole history isn't sent by surprise. QRZ saying "duplicate" counts as uploaded. A QSO QRZ refuses goes in `sync_failures` and isn't tried again until it changes or the user asks to retry. The key is checked with `ACTION=STATUS` before each run, so a bad key stops the run instead of marking every QSO refused. Upload runs every five minutes, 20 seconds after a QSO is logged or changed, and on demand (`POST /qrz/sync`), at most 200 QSOs a run with a short pause between them.
- **Endpoints:** `GET`/`PUT /qrz/settings`, `POST /qrz/test`, `GET /lookup/{call}?refresh`, `GET`/`POST /qrz/sync`, `POST /qrz/sync/retry`. `SHACK_QRZ_XML_URL` and `SHACK_QRZ_LOGBOOK_URL` point the server at a stand-in for testing.
- **TLS:** rustls with the ring crypto provider and the operating system's certificate store; ring builds with the C compiler SQLite already needs, where rustls's default (aws-lc-rs) needs CMake and NASM on Windows.
- **Not yet done:** other lookup services (HamQTH), and using lookups to place cluster spots on the map. Pulling confirmations back is in 12.10.

### 12.7 PSK Reporter

PSK Reporter (pskreporter.info, Philip Gladstone) collects reception reports from stations running WSJT-X, WS, JTDX, fldigi and the like. The server follows the reports of the station's own signal, so the map can show who is hearing it. The server code is `crates/shack-server/src/pskreporter.rs`; the network-free parts (settings, the report, reading the feed's JSON, the topic) are `shackcore::pskreporter`.

- **Source:** the live MQTT feed at `mqtt.pskreporter.info` (Tom Fanning, M0LTE, republishing PSK Reporter with permission; free to use without asking) rather than the HTTP query API, which asks for no more than one query every five minutes and is meant for occasional use. The feed pushes each report as it arrives. Plain MQTT on port 1883 (the data is public and nothing secret is sent), via `rumqttc` without TLS. `SHACK_PSKR_MQTT` (`host:port`) points the server at a stand-in for testing.
- **What is followed:** only reports of the station callsign, `pskr/filter/v2/+/+/{CALL}/#` (a `/` in the callsign written as `.`), as the feed's operators ask: one connection per station, filtered to it. The client id is `ShackSuite-{CALL}-{xxxx}`, keepalive 60 seconds, clean session, QoS 0. A failed or dropped connection is retried after 5 seconds, doubling to 2 minutes; a change of setting or station callsign reconnects at once. Off by default.
- **Reports:** held in memory, not the database: the last two hours, at most 5,000, de-duplicated by the feed's sequence number (overlapping subscriptions repeat reports). Each gets the receiver's position (locator, else the middle of its DXCC entity) and country from the loaded Country Files data, and is pushed as `psk_report`. `GET /pskreporter/reports` returns them newest by report time first (they arrive slightly out of order). The link's state (`off`, `no_callsign`, `connecting`, `connected`, `retrying`) is pushed as `psk_status`, with the count, the newest report's time and the credit line the feed asks to be shown.
- **Map:** a fourth source with its own shape (triangle) and colour, one point per receiver at its latest report, sized by SNR (0 dB and up, down to -12 dB, below). Filtered by one band or all, and by 15 minutes to 2 hours; the readout lists the other bands a receiver heard on. The credit is shown in the key while the source is on.
- **Not yet done:** what this station hears (`+/+/+/{CALL}/#`), mostly the same as WSJT-X's own decodes; activity by grid square; and keeping reports across a server restart.

### 12.8 Rig control

The server controls the radio through Hamlib's `rigctld` (`crates/shack-server/src/rig.rs`; settings, state, the `rigctld` answer parser and mode mapping in `shackcore::rig`). Migration `0008_rig.sql` holds the settings singleton.

- **Managed or external.** In `managed` mode (the default) the server starts `rigctld -m MODEL -r PORT -s BAUD -t PORT -T HOST [extra options]` itself, with no console window on Windows, captures its error output for messages, and kills it when the settings change or the server stops. `rigctld` is found from the setting, the PATH, or `Program Files\hamlib*\bin`. In `external` mode it connects to one already running. Either way other programs (WS set to Hamlib "NET rigctl" at the same address) share the radio, because `rigctld` serves several clients and serialises them. `GET /rig/models` lists the models from `rigctld -l` (cached), for the model picker.
- **Protocol.** Commands are sent in `rigctld`'s extended form (`+\get_freq`), whose answers always end `RPRT n`, so each answer is read to its end without knowing its length; `Key: value` lines are parsed generically. Hamlib error codes are put into words; "not implemented" and "not available" (-4, -11) mark a feature as missing so it isn't asked for again, and time-out, I/O and bus errors (-5, -6, -13) mean the radio isn't answering (`no_radio`) rather than a broken link. An answer taking over 12 seconds counts as a broken link (the stream would be out of step), and the session restarts.
- **One task owns the link.** It reads the radio every `poll_ms` (250–5000, default 1000): frequency, mode and passband, PTT, VFO, and a meter (STRENGTH when receiving; when transmitting RFPOWER_METER, or RFPOWER_METER_WATTS for radios without it such as the FT-857 (`power_w`), SWR and ALC). A `get_level` answered with "invalid parameter" counts as a level the radio lacks and isn't asked for again. The state is pushed as `rig_state` only when it changes. Commands (`Tune`, `Mode`, `Ptt`) come through a channel and are served before the next read (`biased` select), each followed by an immediate read, so a command waits at most one read. Failures retry from 2 seconds, doubling to 30.
- **Tuning.** `POST /rig/tune` takes a frequency (hertz, or as typed: `14.074` MHz, `14074` kHz, `14.074.00`) and optionally a *log* mode, which `rig_mode_for` turns into a rig mode: SSB is LSB below 10 MHz except 60 m, USB above; CW, AM and FM are themselves; other digital modes use the configured `data_mode` (`USB`, or `PKTUSB` for radios with a data mode). The mode is set only if it differs, so the radio's filter choice stays. `POST /rig/mode` sets a rig mode directly.
- **PTT safety.** `POST /rig/ptt {"on": true}` keys the radio for a 3-second lease; the client renews it every second while the key is held and sends `false` on release, window blur, or when the link drops. If renewals stop, the server unkeys within 3 seconds (checked every 250 ms). No transmission keyed through the server lasts longer than `tx_timeout_s` (10–600, default 180); after a time-out, keying is refused (409) until a `false` arrives, so a held or stuck key can't carry on transmitting by renewing. The reason is published in the state's `message`. PTT from other programs is reported but never interfered with.
- **The radio's controls** (`shackcore::rigcaps`). On connecting, the server sends `\dump_caps` and parses Hamlib's description of the radio (`RigCaps`, also at `GET /rig/caps`): functions and levels it can get and set with their ranges, VFOs and VFO operations, preamp and attenuator steps, AGC settings, RIT/XIT limits, CTCSS tones and DCS codes, TX and RX ranges (with antennas and full power), and every `Can set …: Y/E` ability (`E`, emulated, is kept apart). `RigFeatures::from_caps` turns that into the controls a client shows, published in the rig state's `features`: VFOs and operations (A/B, swap, copy), split (whether it is read back, and whether the TX frequency can be set and is read natively: an emulated split frequency is never polled, as it would flick the VFOs), RIT and XIT (offset, and a separate on/off where the radio has one), a curated list of functions (NB, NB2, NR, ANF, MN, APF, ANL, COMP, VOX, TUNER, MON, LOCK) and levels (PREAMP, ATT, AGC, AF, RF, SQL, RFPOWER, MICGAIN) grouped receive/transmit/general, antennas, the ATU tune operation, FM repeater settings, and the amateur bands within the TX ranges. A stepped level with no steps listed (the K2's AGC) isn't offered. Each control says whether the radio reports it (`read`).
- **Setting controls.** `POST /rig/control {id, value, text}` with ids `vfo`, `vfo_op`, `split`, `split_offset` (Hz above the RX frequency), `split_freq`, `rit`, `xit`, `rit_on`, `xit_on`, `func.NAME`, `level.NAME`, `ant`, `band`, `rptr_shift`, `rptr_offs`, `ctcss_tone`, `ctcss_sql`, `dcs_code`, `dcs_sql`. `control_commands` turns a request into `rigctld` commands and refuses anything not in the features (409); ids and text are checked for characters first (400). Values are kept within the radio's ranges. A non-zero RIT/XIT offset also switches RIT/XIT on where that is a separate function. The values set are kept in the state's `controls` (by id) with `read: false`; those the radio reports are read straight back with `read: true`.
- **Reading controls.** After each regular read (not while transmitting), `CONTROLS_PER_READ` (2) of the readable controls are read in turn, so a slow radio (the K2 at 4800 baud) isn't swamped. A control the radio answers as unsupported or invalid is dropped from the rotation.
- **Band switching and band memory.** `{"id": "band", "text": "20m"}` tunes to where the radio was last on that band, by frequency and mode, else to `band_default` (a usual frequency and mode, such as 14.200 USB). The memory (`rig_band_memory`, migration `0024_rig_bands.sql`) follows the radio whoever tunes it, and is saved on leaving a band, every 15 seconds, before a band switch and when the session ends. Only bands in the radio's TX ranges are accepted. A mode the radio lacks isn't set.
- **Choosing and installing Hamlib** (`crates/shack-server/src/hamlib.rs`). `GET /rig/hamlib` lists every `rigctld` found, with `--version`: as configured, installed by the suite, on the PATH, Hamlib's `Program Files` install, and WSJT-X's and WS's `rigctld-wsjtx.exe`. With no path configured the server uses the newest suite install, then the PATH and Hamlib's folders. `GET /rig/hamlib/releases` reads GitHub's release list; `POST /rig/hamlib/install {version}` downloads the Windows build (`hamlib-w64-{v}.zip`), verifies the SHA-256 digest GitHub gives, unpacks it (names escaping the folder are skipped) into `{data}/hamlib/{version}` (or `SHACK_HAMLIB_DIR`), sets `rigctld_path` and reconnects. Hamlib publishes no Linux or macOS builds, so there the endpoint explains how to install the system package. `START_TIMEOUT` is 30 s, as the K2's driver spends about 10 s probing its filters on opening.
- **Logbook.** A Radio tab (display, S-meter, tuning, mode, band buttons, the radio's controls in cards drawn from `features` with unreadable ones dashed, a hold-to-transmit button, settings with a Hamlib section), the frequency and mode in the top bar, a PTT key (default backquote; per computer; held to transmit, swallowed as a character), New QSO following the radio's band, frequency and voice/CW mode until changed by hand, and Tune on cluster spots.
- **Tests** drive the real `rigctld` with Hamlib's dummy radio (model 1, `-P RIG` for PTT): managed start and stop, tuning with mode mapping, the PTT lease and time-out (and refusing to re-key until released), an external `rigctld` shared with another client, the model list, the radio's description and its controls (split, functions, levels, RIT, refusals), band switching with the band memory, and installing a release from a stand-in GitHub (checksum, unpacking, switching to it). `shackcore::rigcaps` is tested against Hamlib 4.7.2's real `dump_caps` for the FT-857 and K2. CI installs `libhamlib-utils`; without `rigctld` those tests pass without running.
- **Built to extend.** Anything that retunes the radio sends a `Command` through `Rig::command`; the link, timing and safety stay in one place. Planned: CW (`send_morse`, keyer speed and memories), Doppler correction for satellites (a task issuing `Tune` about once a second for the uplink and downlink, using the split commands), tuning from map clicks, memories, rotators through `rotctld` the same way, and other backends (OmniRig, flrig) behind the same commands.

### 12.9 Awards: needs and tiers

Every spot and every heard station (each decode's `heard`) also gets `needs`, a list of what it would add for each award, and `tier`, the station summed up for colouring and sorting. Both are computed when read and never stored. The rules are pure functions in `shackcore::awards`; the server's DXCC index (`dxcc.rs`) builds a `Tally` from the log alongside the worked-entity index and with the same cache key.

- **Awards:** DXCC (entity `new`, and `unconfirmed`, `new_band`, `new_mode`), WAZ (CQ zone), ITU zone, WAS (the 50 states, for the USA, Alaska and Hawaii only), four-character grid squares, WPX prefixes (CQ WPX rules: `N8BJQ/7` is `N7`, `PA/N8BJQ` is `PA0`, an all-digit portable part such as `/55` is ignored), and IOTA, SOTA and POTA references. Only DXCC is counted per band and mode, and only DXCC has an `unconfirmed` need.
- **Tiers,** most wanted first: `dxcc` (new entity), `dxcc_unconfirmed`, `slot` (entity new on band or in mode group), `award` (anything else new), then `new_call`, `worked`, `confirmed` from the callsign status. The operator asked for an unconfirmed country to come straight after a new one.
- **Inputs for a station:** entity and zones from the Country Files, which now keeps the per-prefix and per-callsign zone overrides (`AA0(4)[7]`) instead of discarding them; the locator from the decode; state, zones, locator and IOTA from the saved QRZ answer (`callsign_lookups`, no network lookup), only when the callsign isn't signing portable elsewhere; IOTA/SOTA/POTA references parsed from the spot's comment, or for a decode from any spot of the same callsign received in the last 60 minutes. Context is fetched in batches (`IN` lists) per request.
- **Inputs from the log:** entity, zones and prefix from each QSO's callsign, unless the imported ADIF fields `CQZ`, `ITUZ`, `PFX` (kept in `extra_fields`) say otherwise; state, grid, `iota`, `sota_ref` and `pota_ref` from their columns (a POTA field with several parks counts each).
- **Settings:** `0009_awards.sql` holds a singleton `award_settings`: the awards to report (JSON array) and which confirmations count (`confirm_lotw`, `confirm_card` default on; `confirm_eqsl`, `confirm_qrz` default off; QRZ means `APP_QRZLOG_STATUS = 'C'`). `GET`/`PUT /awards/settings`. A change bumps the index generation.
- **Logbook:** the WSJT-X and DX Cluster tabs show the tier as a bar and tag with need tags, optional compact rows, and a station-card view (one card per heard station, or per spotted station and band) sortable by need, signal, distance, audio frequency or frequency, and the same two filters on rows and cards: by need (everything, needed, country needs, new countries, not yet confirmed; also on the DX Cluster tab) and, for decodes, by activity (anything, free to call: CQ, signing off or calling you; or CQ only). The station in WSJT-X's DX Call is marked *Working* and always shown first. Long DXCC names are shortened for display (`shortCountry`). The card order is held while the pointer is over the cards. Tier colours are checked by `check-colours.mjs` (3:1 bars, ΔE ≥ 8 under every colour-blindness simulation).
- **Not yet:** counties (USA-CA), continents (WAC), DXCC Challenge counts as such, VUCC per band, and fetching POTA/SOTA activations from their own spot feeds. The map colours spots and heard stations by tier, with the log's squares and PSK Reporter's triangles in colours kept apart from the tiers (checked by `check-colours.mjs`); mark size still follows the simpler status. Shading of what has been worked is in 12.12.

### 12.10 Background QRZ work

`crates/shack-server/src/qrz_jobs.rs`, settings in `0011_qrz_automation.sql` (singleton: `auto_lookup`, `download_confirmations`, and where the last download got to). Status, progress and results: `GET /qrz/jobs`.

- **One worker, one request a second.** Automatic lookups go first, then the country fix. A lookup answered from a saved answer under 30 days old doesn't wait, so re-running is fast.
- **Automatic lookups** (off by default). `Dxcc::stand_all` sends, through an unbounded channel, every callsign it rates without a saved callbook answer whose tier is needed (which already reflects the awards followed) or, when WAS is among the awards followed, whose entity counts for WAS (K, KL, KH6), unless it is signing portable elsewhere. The worker queues them (at most 300, oldest dropped; each tried at most once a day) when the setting is on. The answer is used from the next decode or spot of the station.
- **Confirmations.** `FETCH` with `STATUS:CONFIRMED,MAX:250,AFTERLOGID:n` (prefixed `MODSINCE:date,` after the first run, using the day before the last run), paging by the highest `APP_QRZLOG_LOGID`. QRZ HTML-escapes the ADIF, so `parse_fetch_reply` takes `ADIF=` up to the next field QRZ adds and unescapes it (URL-encoded too, should it be). `store::apply_qrz_confirmations` matches records as an import does and sets only `extra_fields.APP_QRZLOG_STATUS = 'C'` (and `APP_QRZLOG_QSLDATE`) with `json_set`; it never inserts, and changes no field the upload trigger watches, so confirmed QSOs aren't re-uploaded (QRZ refuses changes to confirmed QSOs). On a schedule every 6 hours (first 90 s after start) when switched on, or `POST /qrz/confirmations`.
- **Country fix.** Every distinct callsign with a country is looked up; where QRZ's `land` and mailing `country` differ (kept as `CallsignInfo.qsl_country`), QSOs whose country equals the mailing country (case-insensitively) get `land`. Nothing else changes; the 500 most recent changes are kept for the report. Stops on `NotConfigured`, after five failures in a row, or on request.
- **Events.** Bulk changes publish one `log_changed` event (rather than a `qso_updated` per QSO) so clients reload the log once.

### 12.11 Watch list and alert sounds

The watch list (Section 8) is implemented more simply than first designed: `0012_watchlist.sql` holds `pattern` (a callsign or prefix matching the start of a callsign, or a `*`/`?` pattern matching the whole of it), an optional `note`, `enabled` and `position`. `GET`/`PUT /watchlist` read and replace the whole list (patterns upper-cased, unusable ones dropped, duplicates kept once). The list is cached with the DXCC index, and `Dxcc::stand_all` gives each spot and heard station `watch`: the first matching entry's note, or its pattern.

The Logbook tags watched stations ★ and can sound alerts, a choice per computer (local storage): calling you, a new country, another country need (unconfirmed, new band or mode; off by default) and the watch list, each with on/off and volume, played with Web Audio. `soundFor` picks the watch list first, then new country, then other country needs; `AlertGate` lets a station sound once per band in 15 minutes. Decodes from the station being worked, from this station and calls to this station (which have their own sound) are left out.

### 12.12 Award map and station check

When the server builds its worked index (12.3) it also keeps one `shackcore::history::Mark` per QSO: callsign, date and time, band, mode, confirmed, DXCC entity, CQ and ITU zones, region, locator (four or six characters) and IOTA reference, with a position (the locator, else the entity). Both endpoints are answered from these in memory.

- **`GET /awards/map`** (`history::award_map`) gathers, for the QSOs a `MarkFilter` keeps (a band; a mode group `cw`, `phone`, `digital`, or a mode as logged), sorted sets of what was worked and which of those are confirmed: entities by primary prefix, CQ and ITU zones, regions as ISO 3166-2 (`US-NV`, `CA-ON`, `AU-NSW`, `JP-13`: ADIF's `STATE` codes for these four countries are ISO's), four-character squares (a six-character locator counts for its square) and six-character subsquares, and islands with where each was first worked.
- **`GET /stations/{call}/check`** gives the callsign's standing for a band and mode (status, tier, needs, watch, as for spots), its entity (a WAE area by its own name with its DXCC entity's prefix), the entity's slots (`history::station_history`: CW, phone and digital on 160 to 6 m and any other band worked, each none, worked or confirmed), and the callsign's own QSOs (count and the newest ten). The Logbook's operating panel and New QSO screen show it as the station is typed.
- **Map data** (Logbook, `src/lib/map/data`, about 3 MB): DXCC entity outlines at two levels of detail, US/VE/VK/JA regions, and CQ and ITU zones, built by `tools/mapdata` from Natural Earth 1:10m admin-1 (public domain), HB9HIL's zone outlines (MIT), k0swe/dxcc-json (ISO country of each entity, Apache-2.0) and Big CTY. Each piece of land goes to an entity by box (island entities), by division (Alaska, Asiatic Russia by federal district, the Azores) or by its country's main entity; ten entities with no land at 1:10m are drawn as dots. The detailed entities also give the map its coastline and DXCC borders from zoom 5 in; the map now zooms to 160× for six-character squares.
- **Spot positions and misreads:** a spot (or heard station without a locator) is placed at the locator in the station's saved callbook answer when it is operating from home (`Standing.home_grid`, `PositionSource::Callbook`), else at its entity's middle (the Logbook marks those distances with ≈). Each spot gets `suspect`: `not_a_callsign` when `spot::plausible_callsign` fails (a one- to three-character prefix, one to four digits, one to five letters, nothing after; the longest `/` part with a digit is the base call), or `one_skimmer` when it would be a new entity and only one `-#` spotter has reported it in the last 15 minutes. A suspect spot's tier is lowered to `new_call` (its needs are kept), so it doesn't sound, tint or sort as needed.
- **Logbook layout:** the window no longer scrolls as a whole; lists, the map and pages scroll inside. The operating panel (UTC and local time, radio or WSJT-X dial, a compact form sharing one `QsoDraft` with New QSO, the station check) sits beside the screens on a 3:2 or wider window and below them otherwise, or where chosen; spots and decodes sent to be logged go to it. The map key folds and can be dragged; labels avoid the boxes over the map.

### 12.13 Propagation and sun indices

- **Reported paths** (`shackcore::propagation`, `shack_server::prop`): a `PathStore` in memory holds who heard whom, grouped by band, source and the two stations' four-character squares, each group keeping its last eight `(time, SNR)` samples; groups are kept three hours and at most 150,000 (pruned each minute, oldest first). A bus listener records cluster spots (spotter → DX; the spotter placed by its locator or the entity of its base call; SNR from a "12 dB" comment), WSJT-X decodes (heard station → this station, placed by `de_grid` or the station grid, band from the last status's dial frequency), exchanges between two other stations seen in decodes (`K1ABC JA1XYZ R-12`: a QSO path, the addressee placed from heard grids or its entity), and PSK Reporter reports of this station. With `global` on, a second MQTT client (`ShackSuite-prop-` and a random number) subscribes to `pskr/filter/v2/{band}/#` for each band in `global_bands` (lower-case, from 160 m to 6 m plus 2 m, at most 12) and records every report carrying both locators.
- **Settings:** `0013_propagation.sql` adds the singleton `propagation_settings` (`global` 0/1, `global_bands` JSON, default `["20m"]`). `GET`/`PUT /prop/settings`; `GET /prop/status` gives the worldwide feed's state (`off`, `connecting`, `connected`, `retrying`), message and reports in the last minute.
- **`GET /prop/paths?bands&minutes&sources&limit`** (minutes 1–180, default 30; limit default 8,000, at most 20,000) returns `PropPath`s newest first: band, mode, source, both ends (call, lat, lon), the best SNR in the window, the age of the newest report, the count, and whether it was a QSO.
- **`GET /prop/season?bands&minutes&days&at`** (defaults 60 and 30) looks through the QSO marks (12.12) for those within `minutes` of the time of day and `days` of the day of year (both measured round the clock and the year) in any year, and returns per band and position the QSOs, years and latest date.
- **Sun indices** (`shackcore::solar`, `shack_server::solar`): fetched from NOAA SWPC (`SHACK_SWPC_URL` overrides the base) once something asks, then every 15 minutes (2 minutes after a failure): F10.7 flux (`/json/f107_cm_flux.json`, newest), the SWPC observed sunspot number (`/json/solar-cycle/swpc_observed_ssn.json`, latest day), the planetary K index and A (the mean of the last eight `a_running` values, `/products/noaa-planetary-k-index.json`), and the GOES 0.1–0.8 nm X-ray class (`/json/goes/primary/xrays-6-hour.json`). Files that fail are named in `error`; the rest still count. `GET /solar` returns `SolarIndices`; a change is pushed as `solar`.
- **Logbook:** the map's propagation layer (Off, Live reports, From my log) draws a band-coloured glow at each end of a path (brightness from SNR and age within the chosen window), great-circle links for reports from the last three minutes and QSOs (at most 600, fainter as they multiply), and in log mode glows where the season's QSOs were. Band colours are `--band-160m` … `--band-2m`, checked by `check-colours.mjs` for neighbouring bands. The operating panel shows the indices on one line under the time, with K ≥ 5, A ≥ 30 and M/X flares flagged.
- **Greyline** (`shackcore::ionosphere::greyline`): the built-in model's D-layer absorption is taken where each hop's rays pass through the D layer (90 km), two to a hop a little in from its ends, each worth half a hop, rather than at the hop's middle: what changes at sunrise and sunset is the sun at the ends. On top, the sunrise and sunset peak median models leave out: per end, a bell curve in time about its sunrise or sunset, offset and spread interpolated on log frequency (160 m: at the event, σ 6 min, 8 dB; 80 m: +5 min, σ 10, 8 dB; 40 m: +30 min, σ 22, 6 dB; nothing from 21 MHz; before sunset by the same offset), times a direction factor (0.3 pointing at the sun to 1 pointing away) and a darkness factor (the highest sun over the other crossings and the far end, from +8° to −4°); a second end adds at half weight. Sunrise and sunset come from the hour angle (cos h0 = (cos 90.833° − sin φ sin δ) / (cos φ cos δ)), so the lift costs next to nothing per path and is in coverage maps too. `BandOutlook.greyline` gives the lift (dB) on the likeliest route when 1 dB or more. `PathForecast.greyline` lists `GreylineWindow`s on 160 m to 17 m, found every two minutes over the next 24 hours (or the UTC day asked for) at 2 dB or more, each with the full model's chance at its peak with and without the lift (`reliability`, `reliability_without`); windows under 10 % are left out. The Logbook shows those raising the chance by 5 points or more (`GREYLINE_MIN_RISE`): the one open now or the next beside Forecast now, a list under the day chart, and a corner mark in the chart's cells for the hours they touch. Sources and figures: the module's documentation.

### 12.14 The log workspace

Migration `0015_qsl_route_and_lotw.sql` adds `qsl_sent_via`, `qsl_rcvd_via` (ADIF B, D, E, M) and `qsl_via` to `qsos`, moving any values an import had kept in `extra_fields`, and indexes the LoTW and card status columns.

- **Listing** (`GET /qsos`) also takes `qsl` (comma-separated `service:state` conditions, all of which must hold: services `card`, `lotw`, `eqsl`, `qrz`; states `not_sent`, `sent`, `to_send` = `R`/`Q`, `rcvd` = `Y`/`V`, `not_rcvd`, `requested` = received `R`), `confirm_by` (the sources that count for `confirmed`, instead of the award settings'), and `sort` (`date`, `call`, `band` (by frequency), `mode`, `country`, `freq`, `name`, `grid`; blanks last) with `dir`. The id breaks ties so paging is stable.
- **`GET /qsos/summary`** takes the same filter and returns `LogSummary`: QSOs, callsigns, countries (as logged), confirmed, days, first and last date, counts per band and per mode, and QSOs per day for the 60 most recent days.
- **`POST /qsos/batch`** (`QsoBatch` of `{id, changes}`) changes confirmation fields only (`BATCH_FIELDS`: the card, LoTW and eQSL status, date and route fields), validated as `PATCH` validates, in one transaction: all or nothing. The reply's `previous` holds the changed fields as they were, so posting it back undoes the batch. Publishes `log_changed`.
- **Logbook:** the Log tab hides the operating panel (unless `panelOnLog`; F2 and Panel toggle it there) and has built-in views plus views saved on this computer, a one-line filter bar whose search box parses tokens (`parseLogSearch` in `@shacksuite/ui`), a virtual list over the whole result (pages of 200 fetched as they scroll into view; the row height is measured), row tints and per-service QSL letters (`qslBadges`, `rowTint`), an inspector with the QSL matrix and the QRZ comparison, and batch actions with undo. **Counts** writes the award settings' confirmation sources, so the log, award progress and spot tiers agree.

### 12.15 Award progress

`shackcore::progress` works out progress from the QSO marks (12.12), which now also carry the continent, WPX prefix, POTA references (a field with several parks counts each) and SOTA reference. Awards: DXCC, DXCC Challenge (entity-band slots on the ten bands 160–6 m), WAZ, ITU zones, WAS (US states only), WAC (six continents), WPX, IOTA, POTA, SOTA, grid squares. Confirmed means confirmed by the award settings' sources: this is personal progress, not sponsor credit.

- **`GET /awards/progress?band&mode`** returns one `AwardProgress` per award without its items: target (the entities in the country data, 40, 90, 50, 6, or none for open-ended awards), worked, confirmed, next and reached milestone, counts per band and mode group, and the eight latest targets first worked.
- **`GET /awards/progress/{award}?band&mode`** returns one award with `items`: every target, worked or not (a fixed list) or every worked one, each with its bands and mode groups worked and confirmed, QSO count and first date.
- **Logbook:** the Awards tab shows a card per award (rings for worked and confirmed, milestones, latest), a band and mode filter, a detail table per award with band and mode-group columns, links from worked targets to the Log, LoTW's newest confirmations, and a banner for milestones reached since the tab was last opened (remembered on this computer).

### 12.16 Logbook of the World

`shack_server::lotw`, with the pure parts in `shackcore::lotw`. Credentials are a `sync_credentials` row (`service = 'lotw'`, password and optional certificate password sealed with the machine key); the rest is the singleton `lotw_settings` (TQSL path, Station Location, upload callsign, upload start date, auto upload and download, last `APP_LoTW_LASTQSL`, last runs and error).

- **Download** (`POST /lotw/download?full`) asks `lotwreport.adi` (`SHACK_LOTW_REPORT_URL` overrides it) with `qso_query=1`, `qso_qsl=yes`, `qso_qsldetail=yes`, `qso_withown=yes` and `qso_qslsince` = the saved `APP_LoTW_LASTQSL` (1945-01-01 the first time or with `full`). A reply without `<EOH>` is LoTW's HTML error page. Each confirmed record is matched to an existing QSO: same callsign, band (when both have one) and mode group (`APP_LoTW_MODEGROUP`, else the mode's), start times within 30 minutes, the same station callsign when both have one, the closest unclaimed first. A match gets `LOTW_QSL_RCVD = Y`, LoTW's date, `LOTW_QSL_SENT = Y`, and the grid, state, county, IOTA, continent, DXCC number and `CQZ`/`ITUZ`/`CREDIT_GRANTED` (in `extra_fields`) where it has none. Nothing is added or replaced. The report lists new confirmations (up to 200) and unmatched records (up to 50).
- **Upload** (`POST /lotw/upload`) takes QSOs with `LOTW_QSL_SENT` not `Y` or `I`, on or after the upload date, whose station callsign is the upload callsign (or empty), up to 2,000, writes them (call, band, freq, mode, submode, date, time, propagation mode, satellite) to a temporary ADIF file and runs `tqsl -x -d -u -a compliant -l LOCATION [-p PASSWORD] FILE`. Exit codes 0, 8 and 9 (all or some already uploaded) mark them sent with today's date; anything else marks nothing and records the meaning and TQSL's last lines. TQSL is the configured path, else the usual install places, else (Windows) the registry's `InstallPath`.
- **`GET /lotw/status`**, **`GET`/`PUT /lotw/settings`**, **`POST /lotw/test`** (a login with no query, and `tqsl -v`). In the background, when switched on: upload a minute after a QSO is logged (here or by WSJT-X) and every 15 minutes while QSOs wait; download every 3 hours. Runs never overlap.
- **Tests** use a stand-in for `lotwreport.adi` and, on Unix, a shell script standing in for TQSL.

### 12.17 DXpeditions

`shack_server::dxped`, with the pure parts (feed parsers, the directory, the activity store and its summary) in `shackcore::dxped`. Off until switched on (`dxped_settings.enabled`, migration `0023_dxpeditions.sql`); each source can then be switched off on its own.

- **Directory.** NG3K's ADXO RSS (`adxo.xml`, every 6 hours), Club Log's expedition list (`expeditions.php?api=1`: call, latest QSO, QSO count; every 30 minutes) and Club Log Live Streams (`livestreams.php?api=1`, every 10 minutes), plus `dxped_manual` (calls added or hidden by the operator). The last copy of each list is kept in `dxped_cache`. `SHACK_DXPED_NG3K_URL`, `SHACK_DXPED_CLUBLOG_URL` and `SHACK_DXPED_LIVESTREAMS_URL` point at stand-ins. An operation is *on now* when today is within its dates (one day's grace after the end), its Club Log log has a QSO from the last 36 hours (and its announced start, if any, has come), or it was added by hand without dates. On-now operations that aren't hidden are *followed*. Unannounced Club Log logs are listed only while on now.
- **Activity.** Reports of followed calls (`followed_call` also accepts `/P`, `/M`, `/QRP`, `/MM`, `/AM`, `/A`, `/digit` endings) become `Sighting`s kept three hours, at most 20,000 a call: cluster spots from the bus (a `-#` spotter counts as a skimmer), this station's WSJT-X decodes (only the station transmitting counts: the sender of a standard message or CQ, or the Fox in the second place of a multi-reply part `HOUND <FOX> report`; a station calling the DXpedition names it too but isn't it; band from the dial plus the audio offset), PSK Reporter (one MQTT connection, `ShackSuite-dxped-xxxx`, subscribed to `pskr/filter/v2/+/+/{CALL}/#` for each followed call, resubscribed when the set changes), and the RBN's relays at `telnet.reversebeacon.net` ports 7000 (CW/RTTY) and 7001 (FT8), logged in with the station callsign and filtered here (`SHACK_RBN_HOST` for a stand-in). Connections are made only while something is followed. Hearers are placed by locator, else their entity, which also gives the continent.
- **Rows.** `GET /dxped/activity?minutes&bands&modes&sources&call` groups the window's sightings by call, band and mode (spots without a mode join a row of the same call and band within 3 kHz): latest frequency and cluster comment, first and last heard, reports, hearers, sources, continents (stations, reports, best SNR), the hearer nearest this station, *heard here* with its best SNR, and the latest locator the DXpedition sent. Followed calls with no rows are listed as `quiet`. Each row's `forecast` is the model's path from the DXpedition (its locator, else its entity) to the station on that band and mode (FT8-like as FT8, CW and RTTY as CW, others as SSB): chance and SNR now, the MUF, the next six hours, the best hour in 24, the first greyline window, distance and heading from the station. Path forecasts are cached ten minutes.
- **Endpoints:** `GET /dxped/status`, `GET`/`PUT /dxped/settings`, `GET /dxped/directory`, `GET /dxped/activity`, `PUT`/`DELETE /dxped/manual/{call}`, `POST /dxped/refresh`. The event stream carries `dxped_changed` at most every five seconds when something new was recorded; clients ask again for their window.

Not yet implemented: WWV/WCY propagation bulletins, sync with Club Log and eQSL (LoTW is in 12.16), IOTA group outlines (the IOTA list is not open data), and states or provinces beyond the US, Canada, Australia and Japan.
