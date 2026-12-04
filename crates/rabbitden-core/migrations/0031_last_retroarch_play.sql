CREATE TABLE last_retroarch_play (
    copy_id TEXT PRIMARY KEY NOT NULL REFERENCES library_entries(id),
    session_id TEXT NOT NULL UNIQUE CHECK (length(session_id) = 32),
    source_sha256 TEXT NOT NULL CHECK (length(source_sha256) = 64),
    page_game_id INTEGER NOT NULL CHECK (page_game_id BETWEEN 1 AND 4294967295),
    ra_hash TEXT NOT NULL CHECK (length(ra_hash) = 32),
    started_at TEXT NOT NULL,
    started_at_micros INTEGER NOT NULL
) STRICT, WITHOUT ROWID;
