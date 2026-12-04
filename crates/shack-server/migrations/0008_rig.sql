-- Schema v8: rig control through Hamlib's rigctld.
--
-- NOTE: sqlx records a checksum of this file. Once released, never edit it: add a new migration.

CREATE TABLE rig_settings (
    id           INTEGER PRIMARY KEY CHECK (id = 1), -- singleton
    enabled      INTEGER NOT NULL DEFAULT 0 CHECK (enabled IN (0, 1)),
    -- 'managed': the server starts rigctld; 'external': one is already running.
    connection   TEXT    NOT NULL DEFAULT 'managed' CHECK (connection IN ('managed', 'external')),
    rigctld_path TEXT    NOT NULL DEFAULT '',      -- empty: look on the PATH and usual folders
    model        INTEGER NOT NULL DEFAULT 1,       -- Hamlib model number (1 = dummy)
    serial_port  TEXT    NOT NULL DEFAULT '',
    baud         INTEGER NOT NULL DEFAULT 0,       -- 0: the model's default
    extra_args   TEXT    NOT NULL DEFAULT '',
    host         TEXT    NOT NULL DEFAULT '127.0.0.1',
    port         INTEGER NOT NULL DEFAULT 4532 CHECK (port BETWEEN 1 AND 65535),
    poll_ms      INTEGER NOT NULL DEFAULT 1000 CHECK (poll_ms BETWEEN 250 AND 5000),
    tx_timeout_s INTEGER NOT NULL DEFAULT 180 CHECK (tx_timeout_s BETWEEN 10 AND 600),
    data_mode    TEXT    NOT NULL DEFAULT 'USB' CHECK (data_mode IN ('USB', 'PKTUSB'))
) STRICT;

INSERT INTO rig_settings (id) VALUES (1);
