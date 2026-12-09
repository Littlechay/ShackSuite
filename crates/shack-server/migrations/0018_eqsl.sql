-- eQSL.cc sync. The username and password are a sync_credentials row (service 'eqsl', the
-- password sealed with the machine key), like LoTW's. eqsl_settings holds the rest.
--
-- NOTE: sqlx records a checksum of this file. Once released, never edit it: add a new migration.

CREATE TABLE eqsl_settings (
    id                INTEGER PRIMARY KEY CHECK (id = 1), -- singleton
    -- For accounts with more than one QTH for the callsign; empty for the usual one.
    qth_nickname      TEXT    NOT NULL DEFAULT '',
    -- Only QSOs made with this callsign (or with none recorded) are uploaded. Empty: the eQSL
    -- username.
    upload_callsign   TEXT    NOT NULL DEFAULT '',
    -- Only QSOs on or after this date (YYYY-MM-DD) are uploaded. Set to today when upload is
    -- first switched on.
    upload_since      TEXT,
    auto_upload       INTEGER NOT NULL DEFAULT 0 CHECK (auto_upload IN (0, 1)),
    auto_download     INTEGER NOT NULL DEFAULT 0 CHECK (auto_download IN (0, 1)),
    -- The next download asks for eQSLs that reached eQSL after this (YYYY-MM-DD HH:MM UTC).
    received_since    TEXT,
    last_download_at  TEXT,
    last_download     TEXT, -- JSON summary of what it did
    last_upload_at    TEXT,
    last_upload       TEXT, -- JSON summary
    last_error        TEXT
) STRICT;

INSERT INTO eqsl_settings (id) VALUES (1);

CREATE INDEX idx_qsos_eqsl ON qsos (eqsl_qsl_rcvd, eqsl_qsl_sent);
