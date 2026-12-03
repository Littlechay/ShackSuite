-- Schema v1: QSOs, station settings and (minimal) contests.
--
-- Implements the first part of shack-suite-data-model-and-sync-design.md.
-- Spots, the watchlist and sync credentials arrive in later migrations.
--
-- Conventions
--   * Every table is STRICT, so SQLite enforces the declared column types.
--   * Dates are ISO 8601 text in UTC ('YYYY-MM-DD') and times are 'HH:MM:SS' in UTC.
--     ADIF's YYYYMMDD and HHMMSS forms are converted on import and export.
--   * freq is in MHz and tx_power is in watts, as in ADIF.
--   * created_at and updated_at are ISO 8601 UTC timestamps with millisecond precision.
--   * Status columns (qsl_sent, lotw_qsl_rcvd and so on) hold ADIF enumeration codes such as
--     'Y' and 'N'. They are validated in shackcore rather than by the database, so the allowed
--     values can change without rebuilding the table.
--
-- NOTE: sqlx records a checksum of this file. Once released, never edit it: add a new migration.

CREATE TABLE station_settings (
    id           INTEGER PRIMARY KEY CHECK (id = 1), -- singleton: at most one row
    callsign     TEXT NOT NULL,
    grid_square  TEXT,
    qth          TEXT,
    country      TEXT,
    dxcc         INTEGER,
    timezone     TEXT,
    station_name TEXT,
    updated_at   TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
) STRICT;

-- Minimal for now. The Cabrillo category and club columns, and the contest exchange format
-- (still an open design question), are added by later migrations with ALTER TABLE ... ADD COLUMN.
CREATE TABLE contests (
    id             INTEGER PRIMARY KEY AUTOINCREMENT,
    contest_name   TEXT NOT NULL,
    instance_label TEXT NOT NULL UNIQUE, -- e.g. 'CQ WW SSB 2026'
    start_date     TEXT,
    end_date       TEXT,
    created_at     TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
) STRICT;

CREATE TABLE qsos (
    id INTEGER PRIMARY KEY AUTOINCREMENT,

    -- Core QSO facts
    callsign TEXT NOT NULL,
    band     TEXT,
    freq     REAL,
    mode     TEXT NOT NULL,
    submode  TEXT,
    qso_date TEXT NOT NULL,
    time_on  TEXT NOT NULL,
    time_off TEXT,
    rst_sent TEXT,
    rst_rcvd TEXT,
    tx_power REAL,

    -- Station and operator context
    operator_callsign TEXT,
    station_callsign  TEXT,
    my_gridsquare     TEXT,
    my_state          TEXT,
    my_country        TEXT,

    -- Contact enrichment (from callsign lookups)
    name      TEXT,
    qth       TEXT,
    grid      TEXT,
    country   TEXT,
    dxcc      INTEGER,
    continent TEXT,
    state     TEXT,
    county    TEXT,
    iota      TEXT,
    sota_ref  TEXT,
    pota_ref  TEXT,

    -- Satellite and propagation
    sat_name         TEXT,
    sat_mode         TEXT,
    propagation_mode TEXT,

    -- Contest
    contest_id    INTEGER REFERENCES contests (id),
    srx           INTEGER,
    stx           INTEGER,
    exchange_sent TEXT,
    exchange_rcvd TEXT,

    -- External sync and confirmation status: paper QSL, then one group per service
    qsl_sent      TEXT,
    qsl_rcvd      TEXT,
    qsl_sent_date TEXT,
    qsl_rcvd_date TEXT,

    lotw_qsl_sent  TEXT,
    lotw_qsl_rcvd  TEXT,
    lotw_sent_date TEXT,
    lotw_rcvd_date TEXT,

    clublog_upload_status TEXT,
    clublog_upload_date   TEXT,

    qrz_upload_status TEXT,
    qrz_upload_date   TEXT,

    eqsl_qsl_sent  TEXT,
    eqsl_qsl_rcvd  TEXT,
    eqsl_sent_date TEXT,
    eqsl_rcvd_date TEXT,

    -- Shack Suite metadata (exported to ADIF as APP_SHACKSUITE_* fields)
    source            TEXT NOT NULL DEFAULT 'manual',
    created_by_client TEXT,
    created_at        TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    updated_at        TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
) STRICT;

-- Log view ordering.
CREATE INDEX idx_qsos_datetime ON qsos (qso_date, time_on);
-- "Worked before" lookups for the cluster and contest clients; also serves callsign-only searches.
CREATE INDEX idx_qsos_callsign_band_mode ON qsos (callsign, band, mode);
-- Pulling one contest's QSOs out for Cabrillo export.
CREATE INDEX idx_qsos_contest_id ON qsos (contest_id);

-- Keep updated_at current. The WHEN clause stops the trigger re-firing itself and lets a caller
-- set updated_at explicitly (for example when restoring from an ADIF backup).
CREATE TRIGGER qsos_touch_updated_at
AFTER UPDATE ON qsos
FOR EACH ROW
WHEN NEW.updated_at = OLD.updated_at
BEGIN
    UPDATE qsos SET updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = NEW.id;
END;

CREATE TRIGGER station_settings_touch_updated_at
AFTER UPDATE ON station_settings
FOR EACH ROW
WHEN NEW.updated_at = OLD.updated_at
BEGIN
    UPDATE station_settings SET updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = NEW.id;
END;
