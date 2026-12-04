-- QRZ.com: credentials, callsign lookups and logbook upload.
--
-- sync_credentials holds one row per external service (QRZ now; LoTW, Club Log and eQSL
-- later), as the data model document, Section 3.3, describes. Secrets (passwords, API keys)
-- are never stored in plain text: `secret` is a JSON object encrypted with the machine key
-- (ChaCha20-Poly1305; see src/secrets.rs). The username is not secret and is kept readable.
CREATE TABLE sync_credentials (
    service          TEXT PRIMARY KEY,
    username         TEXT NOT NULL DEFAULT '',
    secret           BLOB,
    -- Callsign lookups (QRZ's XML service).
    lookups_enabled  INTEGER NOT NULL DEFAULT 1,
    -- Logbook upload.
    sync_enabled     INTEGER NOT NULL DEFAULT 0,
    -- Only QSOs on or after this date (YYYY-MM-DD) are uploaded, so enabling upload doesn't
    -- send a whole history by surprise.
    upload_since     TEXT,
    last_sync_at     TEXT,
    last_sync_status TEXT,
    last_error       TEXT
) STRICT;

-- Answers from callsign lookup services, kept so a callsign isn't looked up again for a while
-- and can still be shown when the service can't be reached. `data` is the JSON the API
-- returns.
CREATE TABLE callsign_lookups (
    callsign   TEXT NOT NULL,
    source     TEXT NOT NULL,
    data       TEXT NOT NULL,
    fetched_at TEXT NOT NULL,
    PRIMARY KEY (callsign, source)
) STRICT;

-- QSOs a service refused. A refused QSO isn't tried again until it changes (its updated_at
-- moves on) or the user asks to retry, so one bad record can't be resent for ever.
CREATE TABLE sync_failures (
    service        TEXT NOT NULL,
    qso_id         INTEGER NOT NULL REFERENCES qsos (id) ON DELETE CASCADE,
    qso_updated_at TEXT NOT NULL,
    error          TEXT NOT NULL,
    at             TEXT NOT NULL,
    PRIMARY KEY (service, qso_id)
) STRICT;

-- ADIF's QRZCOM_QSO_UPLOAD_STATUS: Y uploaded, N do not upload, M modified since upload.
-- Changing what a QSO says after it was uploaded marks it M, so the next upload replaces the
-- copy on QRZ. Setting the status itself, or filling in confirmations, doesn't.
CREATE TRIGGER qsos_qrz_modified
AFTER UPDATE OF callsign, band, freq, mode, submode, qso_date, time_on, time_off, rst_sent,
                rst_rcvd, tx_power, station_callsign, operator_callsign, my_gridsquare, name,
                qth, grid, comment
ON qsos
FOR EACH ROW
WHEN OLD.qrz_upload_status = 'Y' AND NEW.qrz_upload_status IS 'Y'
BEGIN
    UPDATE qsos SET qrz_upload_status = 'M' WHERE id = NEW.id;
END;
