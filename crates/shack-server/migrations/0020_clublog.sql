-- Club Log sync, through Club Log's REST API (https://clublog.org/api/v1). The user's API
-- token is a sync_credentials row (service 'clublog', sealed with the machine key) and its
-- username is the callsign whose log it is. clublog_settings holds the rest.
--
-- Uploads use the ADIF columns clublog_upload_status and clublog_upload_date. A Club Log match
-- (the other station's log has the QSO too) is kept as the extra field APP_CLUBLOG_MATCH = 'Y',
-- with APP_CLUBLOG_MATCH_DATE; Club Log's own id for the QSO is APP_CLUBLOG_QSOID.
--
-- NOTE: sqlx records a checksum of this file. Once released, never edit it: add a new migration.

CREATE TABLE clublog_settings (
    id                INTEGER PRIMARY KEY CHECK (id = 1), -- singleton
    -- Only QSOs on or after this date (YYYY-MM-DD) are uploaded. Set to today when upload is
    -- first switched on.
    upload_since      TEXT,
    auto_upload       INTEGER NOT NULL DEFAULT 0 CHECK (auto_upload IN (0, 1)),
    auto_download     INTEGER NOT NULL DEFAULT 0 CHECK (auto_download IN (0, 1)),
    -- The next download asks for matches Club Log found after this (ISO 8601 UTC).
    matches_since     TEXT,
    last_download_at  TEXT,
    last_download     TEXT, -- JSON summary of what it did
    last_upload_at    TEXT,
    last_upload       TEXT, -- JSON summary
    last_error        TEXT,
    -- The start of Club Log's last unexpected answer, for working out what went wrong.
    last_reply        TEXT
) STRICT;

INSERT INTO clublog_settings (id) VALUES (1);

-- Club Log matches can count as confirmations, as LoTW, cards, eQSL and QRZ can.
ALTER TABLE award_settings ADD COLUMN confirm_clublog INTEGER NOT NULL DEFAULT 0
    CHECK (confirm_clublog IN (0, 1));
