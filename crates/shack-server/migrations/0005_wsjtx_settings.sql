-- Schema v5: where the server listens for WSJT-X's UDP messages.
--
-- NOTE: sqlx records a checksum of this file. Once released, never edit it: add a new migration.

CREATE TABLE wsjtx_settings (
    id           INTEGER PRIMARY KEY CHECK (id = 1), -- singleton
    enabled      INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0, 1)),
    bind_address TEXT    NOT NULL DEFAULT '127.0.0.1',
    port         INTEGER NOT NULL DEFAULT 2237 CHECK (port BETWEEN 1 AND 65535)
) STRICT;

INSERT INTO wsjtx_settings (id) VALUES (1);
