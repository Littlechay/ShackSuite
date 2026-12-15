-- Schema v25: the station's equipment. Its radios and antennas, which of them are in use
-- (the antenna last used on each band), and what forecasts assume of the station at the
-- other end, as one JSON document (shackcore::equipment::Equipment). Shared by every client.
--
-- Numbered 25: 23 is the DXpeditions module's, 24 the radio's band memory.
--
-- NOTE: sqlx records a checksum of this file. Once released, never edit it: add a new migration.

CREATE TABLE equipment (
    id  INTEGER PRIMARY KEY CHECK (id = 1),
    doc TEXT    NOT NULL CHECK (json_valid(doc))
) STRICT;
