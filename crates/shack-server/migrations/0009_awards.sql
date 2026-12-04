-- Schema v9: which awards the needs shown for spots and decodes cover, and which
-- confirmations count.
--
-- NOTE: sqlx records a checksum of this file. Once released, never edit it: add a new migration.

CREATE TABLE award_settings (
    id            INTEGER PRIMARY KEY CHECK (id = 1), -- singleton
    -- JSON array of award names: dxcc, waz, itu, was, grid, wpx, iota, sota, pota.
    awards        TEXT    NOT NULL DEFAULT '["dxcc","waz","itu","was","grid","wpx","iota","sota","pota"]',
    confirm_lotw  INTEGER NOT NULL DEFAULT 1 CHECK (confirm_lotw IN (0, 1)),
    confirm_card  INTEGER NOT NULL DEFAULT 1 CHECK (confirm_card IN (0, 1)),
    confirm_eqsl  INTEGER NOT NULL DEFAULT 0 CHECK (confirm_eqsl IN (0, 1)),
    confirm_qrz   INTEGER NOT NULL DEFAULT 0 CHECK (confirm_qrz IN (0, 1))
) STRICT;

INSERT INTO award_settings (id) VALUES (1);
