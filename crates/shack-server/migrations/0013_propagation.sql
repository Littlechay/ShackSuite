-- The propagation layer's server-side choices (a singleton). Following PSK Reporter's
-- worldwide feed is off until switched on; `global_bands` is a JSON array of bands ("20m").
CREATE TABLE propagation_settings (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    global INTEGER NOT NULL DEFAULT 0,
    global_bands TEXT NOT NULL DEFAULT '["20m"]'
) STRICT;

INSERT INTO propagation_settings (id) VALUES (1);
