-- DXpeditions (section 12.x of the design document): which operations are on now, and where
-- each is being heard. The module is off until switched on; once on, each source can be
-- turned off on its own.
CREATE TABLE dxped_settings (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    enabled INTEGER NOT NULL DEFAULT 0,
    ng3k INTEGER NOT NULL DEFAULT 1,
    clublog INTEGER NOT NULL DEFAULT 1,
    pskreporter INTEGER NOT NULL DEFAULT 1,
    rbn INTEGER NOT NULL DEFAULT 1
) STRICT;

INSERT INTO dxped_settings (id) VALUES (1);

-- Calls the operator added by hand (with or without dates), or hid.
CREATE TABLE dxped_manual (
    call TEXT PRIMARY KEY,
    entity TEXT,
    start_date TEXT,
    end_date TEXT,
    note TEXT,
    hidden INTEGER NOT NULL DEFAULT 0,
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
) STRICT;

-- The last copy of each list fetched (`ng3k`, `clublog`, `livestreams`), so a restart without
-- the internet still knows who is out there.
CREATE TABLE dxped_cache (
    source TEXT PRIMARY KEY,
    body TEXT NOT NULL,
    fetched_at INTEGER NOT NULL
) STRICT;
