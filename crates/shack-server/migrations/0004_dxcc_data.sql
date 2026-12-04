-- Schema v4: the Country Files (cty.dat) text the user loaded, used to find a callsign's DXCC
-- entity. Absent until the user loads a file. The text is stored whole so every client sees
-- the same data and the server can re-parse it on start.
--
-- NOTE: sqlx records a checksum of this file. Once released, never edit it: add a new migration.

CREATE TABLE dxcc_data (
    id        INTEGER PRIMARY KEY CHECK (id = 1), -- singleton
    content   TEXT NOT NULL,
    loaded_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
) STRICT;
