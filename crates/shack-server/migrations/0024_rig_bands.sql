-- Schema v24: the radio's band memory, for band switching.
--
-- NOTE: sqlx records a checksum of this file. Once released, never edit it: add a new migration.

-- Where the radio was last on each band, so that switching back to a band returns to the
-- frequency and mode last used there, as a radio's own band stack does.
CREATE TABLE rig_band_memory (
    band     TEXT    PRIMARY KEY,           -- ADIF band name: '20m'
    freq_hz  INTEGER NOT NULL,
    rig_mode TEXT,                          -- Hamlib's mode name: 'USB', 'CW'
    updated  TEXT    NOT NULL               -- ISO 8601 UTC
) STRICT;
