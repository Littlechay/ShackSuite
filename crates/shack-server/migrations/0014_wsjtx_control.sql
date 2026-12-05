-- Schema v14: more control of WSJT-X from the Logbook.
--
-- NOTE: sqlx records a checksum of this file. Once released, never edit it: add a new migration.

-- Which stations are coloured in WSJT-X's Band Activity window (a JSON array of
-- dxcc, dxcc_unconfirmed, slot, award, watch), and whether WSJT-X is sent the station's
-- locator when they differ (for portable and mobile operating).
ALTER TABLE wsjtx_settings
    ADD COLUMN highlight TEXT NOT NULL DEFAULT '["dxcc","dxcc_unconfirmed","slot","watch"]';
ALTER TABLE wsjtx_settings
    ADD COLUMN send_locator INTEGER NOT NULL DEFAULT 1 CHECK (send_locator IN (0, 1));
