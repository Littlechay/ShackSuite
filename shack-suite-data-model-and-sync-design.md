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

Sync requires storing sensitive credentials per service: API keys (QRZ, ClubLog), username/password (eQSL), and a signing certificate (LoTW). These are stored **encrypted at rest in the database, keyed to a locally-stored machine key** — not in plain text, and not relying on an external secrets service.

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
| `grid` | |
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

1. ~~Exact field types for each column~~ — **resolved** for QSOs, Station Settings and Contests by migration 0001 (see Section 12); still open for Spots, Watchlist and sync credentials
2. Default spot retention window (hours) — and whether it's user-configurable per install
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

### 12.1 API and ADIF (first implementation)

Endpoints under `/api/v1` (the OpenAPI document at `/api/v1/openapi.json` is authoritative):

| Endpoint | Purpose |
|---|---|
| `GET`, `PUT /station` | Read or replace the single station settings row |
| `POST /qsos` | Add a QSO (validated and normalised; 400 with a message if invalid) |
| `GET /qsos?limit&offset` | Page through the log, newest first (default 100, maximum 1000) |
| `GET /qsos/{id}` | Fetch one QSO |
| `POST /adif/import?mode&dry_run&time_tolerance_minutes` | Import an `.adi` file (body is the file); returns an import report. `mode` is `merge` (default), `overwrite` or `skip`; `dry_run=true` reports without changing anything |
| `GET /adif/export` | Download the whole log as ADIF |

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
- QSOs cannot yet be edited or deleted through the API, and the duplicate rule is fixed.
- Browser requests are accepted only from the desktop client's origins (Tauri's webview and the Vite dev server on port 1420), so a web page you happen to visit cannot read or change the log through localhost. Requests with no `Origin` header, such as curl or native clients, are unaffected. This is a stopgap until Phase 2 authentication.

**Not yet implemented:** Spots, Watchlist and the sync credentials table.
