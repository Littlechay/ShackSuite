-- Schema v10: forget saved QRZ.com answers so they are fetched again.
--
-- Earlier versions took a callsign's country from QRZ's QSL mailing address (`country`)
-- rather than the callsign's DXCC country (`land`), so a station whose cards go via a
-- manager abroad was saved with the wrong country. The answers are only a cache.
--
-- NOTE: sqlx records a checksum of this file. Once released, never edit it: add a new migration.

DELETE FROM callsign_lookups WHERE source = 'qrz';
