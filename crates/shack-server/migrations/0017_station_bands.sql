-- The bands the station works on, as a JSON array of ADIF band names (NULL: not chosen).
-- Clients show only these in band lists, filters and charts.
ALTER TABLE station_settings ADD COLUMN bands TEXT CHECK (bands IS NULL OR json_valid(bands));
