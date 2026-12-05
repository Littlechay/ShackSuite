-- Schema v12: the watch list. Callsigns or patterns the operator wants to hear about: spots
-- and stations heard that match are marked, and the Logbook can sound an alert for them.
-- Shared by every client of the server.
--
-- NOTE: sqlx records a checksum of this file. Once released, never edit it: add a new migration.

CREATE TABLE watchlist (
    id       INTEGER PRIMARY KEY,
    -- A callsign or prefix (`VP8`, matching callsigns that start with it), or a pattern with
    -- `*` and `?` that must match the whole callsign (`*/MM`).
    pattern  TEXT    NOT NULL UNIQUE,
    note     TEXT,
    enabled  INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0, 1)),
    position INTEGER NOT NULL DEFAULT 0
) STRICT;
