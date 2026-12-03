-- Adds the comment, notes and end-date fields, and a catch-all for ADIF fields the program
-- does not use yet, so that importing a log loses nothing.
--
-- extra_fields holds a JSON object of ADIF field name to value, exactly as imported. It is
-- written back on ADIF export. Fields are promoted to real columns when features need them.

ALTER TABLE qsos ADD COLUMN comment TEXT;
ALTER TABLE qsos ADD COLUMN notes TEXT;
ALTER TABLE qsos ADD COLUMN qso_date_off TEXT;
ALTER TABLE qsos ADD COLUMN extra_fields TEXT;
