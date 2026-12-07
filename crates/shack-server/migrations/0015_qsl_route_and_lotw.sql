-- Schema v15: how paper QSLs travel, and LoTW sync.
--
-- QSL_SENT_VIA, QSL_RCVD_VIA and QSL_VIA become real columns so the log can show and filter
-- them. Values already imported into extra_fields move across, so nothing is lost or kept
-- twice.
--
-- LoTW sync keeps its username and password in sync_credentials (service 'lotw', password
-- sealed with the machine key), like QRZ. lotw_settings holds the rest: where TQSL is, which
-- Station Location signs uploads, and how far confirmation downloads have got.
--
-- NOTE: sqlx records a checksum of this file. Once released, never edit it: add a new migration.

ALTER TABLE qsos ADD COLUMN qsl_sent_via TEXT;
ALTER TABLE qsos ADD COLUMN qsl_rcvd_via TEXT;
ALTER TABLE qsos ADD COLUMN qsl_via TEXT;

UPDATE qsos SET
    qsl_sent_via = UPPER(TRIM(json_extract(extra_fields, '$.QSL_SENT_VIA'))),
    qsl_rcvd_via = UPPER(TRIM(json_extract(extra_fields, '$.QSL_RCVD_VIA'))),
    qsl_via = TRIM(json_extract(extra_fields, '$.QSL_VIA')),
    extra_fields = json_remove(extra_fields, '$.QSL_SENT_VIA', '$.QSL_RCVD_VIA', '$.QSL_VIA')
WHERE extra_fields IS NOT NULL
  AND (json_extract(extra_fields, '$.QSL_SENT_VIA') IS NOT NULL
       OR json_extract(extra_fields, '$.QSL_RCVD_VIA') IS NOT NULL
       OR json_extract(extra_fields, '$.QSL_VIA') IS NOT NULL);

-- Only B, D, E and M are ADIF values; anything else imported is dropped rather than kept wrong.
UPDATE qsos SET qsl_sent_via = NULL WHERE qsl_sent_via NOT IN ('B', 'D', 'E', 'M');
UPDATE qsos SET qsl_rcvd_via = NULL WHERE qsl_rcvd_via NOT IN ('B', 'D', 'E', 'M');
UPDATE qsos SET qsl_via = NULL WHERE qsl_via = '';
UPDATE qsos SET extra_fields = NULL WHERE extra_fields = '{}';

CREATE TABLE lotw_settings (
    id                INTEGER PRIMARY KEY CHECK (id = 1), -- singleton
    -- Full path of TQSL (tqsl.exe on Windows). Empty means "find it".
    tqsl_path         TEXT    NOT NULL DEFAULT '',
    -- The TQSL Station Location that signs uploads.
    station_location  TEXT    NOT NULL DEFAULT '',
    -- Only QSOs made with this callsign (or with none recorded) are uploaded. Empty: the
    -- station callsign from the station settings.
    upload_callsign   TEXT    NOT NULL DEFAULT '',
    -- Only QSOs on or after this date (YYYY-MM-DD) are uploaded, so switching upload on
    -- doesn't sign a whole history by surprise. Set to today when upload is first switched on.
    upload_since      TEXT,
    auto_upload       INTEGER NOT NULL DEFAULT 0 CHECK (auto_upload IN (0, 1)),
    auto_download     INTEGER NOT NULL DEFAULT 0 CHECK (auto_download IN (0, 1)),
    -- APP_LoTW_LASTQSL from the last download: the next download asks for QSLs since then.
    last_qsl          TEXT,
    last_download_at  TEXT,
    last_download     TEXT, -- JSON summary of what it did
    last_upload_at    TEXT,
    last_upload       TEXT, -- JSON summary
    last_error        TEXT
) STRICT;

INSERT INTO lotw_settings (id) VALUES (1);

-- The QSL routes are filtered on; LoTW's state is the most common filter of all.
CREATE INDEX idx_qsos_lotw ON qsos (lotw_qsl_rcvd, lotw_qsl_sent);
CREATE INDEX idx_qsos_card ON qsos (qsl_rcvd, qsl_sent);
