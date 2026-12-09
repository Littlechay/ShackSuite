-- The IOTA directory, downloaded from the IOTA programme on this computer (it is published for
-- personal, non-commercial use, so it isn't shipped), and QSOs the user has said don't count
-- for IOTA, so the finder leaves them out.
--
-- NOTE: sqlx records a checksum of this file. Once released, never edit it: add a new migration.

CREATE TABLE iota_groups (
    refno     TEXT PRIMARY KEY,
    name      TEXT NOT NULL,
    -- The DXCC entities the group is in, comma-separated (Great Britain's is in three).
    dxcc      TEXT NOT NULL DEFAULT '',
    -- The box around the group, as the directory gives it (either way round).
    lat_a     REAL NOT NULL,
    lat_b     REAL NOT NULL,
    lon_a     REAL NOT NULL,
    lon_b     REAL NOT NULL,
    whitelist INTEGER NOT NULL DEFAULT 0 CHECK (whitelist IN (0, 1)),
    comment   TEXT NOT NULL DEFAULT ''
) STRICT;

-- DXCC entities that are a single IOTA group.
CREATE TABLE iota_one_dxcc (
    dxcc  INTEGER PRIMARY KEY,
    refno TEXT NOT NULL
) STRICT;

CREATE TABLE iota_meta (
    id         INTEGER PRIMARY KEY CHECK (id = 1), -- singleton
    updated_at TEXT
) STRICT;

INSERT INTO iota_meta (id) VALUES (1);

CREATE TABLE iota_dismissed (
    qso_id INTEGER PRIMARY KEY REFERENCES qsos (id) ON DELETE CASCADE
) STRICT;
