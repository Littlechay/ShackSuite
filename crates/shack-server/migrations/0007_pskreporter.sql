-- Schema v7: whether to follow PSK Reporter's live feed of reports of this station.
--
-- NOTE: sqlx records a checksum of this file. Once released, never edit it: add a new migration.

CREATE TABLE pskreporter_settings (
    id      INTEGER PRIMARY KEY CHECK (id = 1), -- singleton
    enabled INTEGER NOT NULL DEFAULT 0 CHECK (enabled IN (0, 1))
) STRICT;

INSERT INTO pskreporter_settings (id) VALUES (1);
