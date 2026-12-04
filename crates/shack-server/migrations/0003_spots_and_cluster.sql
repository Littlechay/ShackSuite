-- Schema version 3: DX cluster spots and the cluster connection settings.
--
-- Spots are held by the server so a client that connects mid-session sees recent history and
-- every client sees the same feed. "Already worked" is not stored: it is worked out from the
-- qsos table whenever spots are read.

CREATE TABLE cluster_settings (
    id              INTEGER PRIMARY KEY CHECK (id = 1),
    host            TEXT    NOT NULL DEFAULT '',
    port            INTEGER NOT NULL DEFAULT 7300 CHECK (port BETWEEN 1 AND 65535),
    login_callsign  TEXT,
    auto_connect    INTEGER NOT NULL DEFAULT 0 CHECK (auto_connect IN (0, 1)),
    -- JSON array of commands sent after logging in.
    login_commands  TEXT    NOT NULL DEFAULT '[]',
    retention_hours INTEGER NOT NULL DEFAULT 24 CHECK (retention_hours BETWEEN 1 AND 168)
) STRICT;

INSERT INTO cluster_settings (id) VALUES (1);

CREATE TABLE spots (
    id          INTEGER PRIMARY KEY,
    source      TEXT    NOT NULL DEFAULT 'cluster',
    spotter     TEXT,
    dx_call     TEXT    NOT NULL,
    freq_khz    REAL    NOT NULL,
    band        TEXT,
    mode        TEXT,
    comment     TEXT,
    grid        TEXT,
    -- ISO 8601 UTC, to the minute (cluster spots carry no seconds).
    spot_time   TEXT    NOT NULL,
    received_at TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
) STRICT;

-- The same spot repeated (a node replaying history after a reconnect) is stored once.
CREATE UNIQUE INDEX idx_spots_unique ON spots (dx_call, IFNULL(spotter, ''), freq_khz, spot_time);
CREATE INDEX idx_spots_time ON spots (spot_time);
CREATE INDEX idx_spots_call ON spots (dx_call);
