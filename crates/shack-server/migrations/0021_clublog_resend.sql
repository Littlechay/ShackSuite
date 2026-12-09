-- ADIF's CLUBLOG_QSO_UPLOAD_STATUS: Y uploaded, N do not upload, M modified since upload.
-- Changing a QSO after it went to Club Log marks it M, so the next upload sends it again and
-- Club Log brings its copy up to date. That includes the card being sent or received: Club
-- Log uses the card's status to close requests made through its OQRS.
--
-- NOTE: sqlx records a checksum of this file. Once released, never edit it: add a new migration.

CREATE TRIGGER qsos_clublog_modified
AFTER UPDATE OF callsign, band, freq, mode, submode, qso_date, time_on, rst_sent, rst_rcvd,
                station_callsign, operator_callsign, grid, qsl_sent, qsl_rcvd, qsl_sent_date,
                qsl_rcvd_date, qsl_sent_via, qsl_rcvd_via
ON qsos
FOR EACH ROW
WHEN OLD.clublog_upload_status = 'Y' AND NEW.clublog_upload_status IS 'Y'
BEGIN
    UPDATE qsos SET clublog_upload_status = 'M' WHERE id = NEW.id;
END;
