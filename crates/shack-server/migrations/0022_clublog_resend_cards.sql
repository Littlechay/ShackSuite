-- QSOs uploaded to Club Log before card statuses were sent with them (before 0021) went without
-- their card. Mark those with a card received as changed, once, so the next upload sends them
-- again with QSL_RCVD and Club Log has the card records too.
--
-- NOTE: sqlx records a checksum of this file. Once released, never edit it: add a new migration.

UPDATE qsos SET clublog_upload_status = 'M'
WHERE clublog_upload_status = 'Y' AND qsl_rcvd IN ('Y', 'V');
