-- Schema v11: background QRZ.com work. Automatic lookups of stations heard or spotted, and
-- downloading confirmations from the QRZ logbook, with where the last download got to.
--
-- NOTE: sqlx records a checksum of this file. Once released, never edit it: add a new migration.

CREATE TABLE qrz_automation (
    id                       INTEGER PRIMARY KEY CHECK (id = 1), -- singleton
    auto_lookup              INTEGER NOT NULL DEFAULT 0 CHECK (auto_lookup IN (0, 1)),
    download_confirmations   INTEGER NOT NULL DEFAULT 0 CHECK (download_confirmations IN (0, 1)),
    confirmations_since      TEXT,    -- YYYY-MM-DD: the next download asks for changes since
    confirmations_last_run   TEXT,    -- ISO 8601 UTC
    confirmations_last_result TEXT,
    confirmations_failed     INTEGER NOT NULL DEFAULT 0 CHECK (confirmations_failed IN (0, 1))
) STRICT;

INSERT INTO qrz_automation (id) VALUES (1);
