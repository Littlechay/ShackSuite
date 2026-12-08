-- Matching LoTW confirmations (and other services' to come) looks QSOs up by callsign
-- regardless of case. Without this index each confirmation scanned the whole log.
CREATE INDEX idx_qsos_upper_callsign ON qsos (UPPER(callsign));
