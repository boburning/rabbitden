CREATE TABLE ra_system_roster (
    id INTEGER PRIMARY KEY NOT NULL CHECK (id = 1),
    source_url TEXT NOT NULL,
    captured_at TEXT NOT NULL,
    capture_sha256 TEXT NOT NULL,
    systems TEXT NOT NULL
) STRICT;
