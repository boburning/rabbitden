CREATE TABLE retroarch_play_order (
    singleton INTEGER PRIMARY KEY CHECK (singleton = 1),
    last_order INTEGER NOT NULL CHECK (last_order >= 0),
    invalid_through_order INTEGER NOT NULL CHECK (invalid_through_order BETWEEN 0 AND last_order)
) STRICT;

INSERT INTO retroarch_play_order (singleton, last_order, invalid_through_order) VALUES (1, 0, 0);

CREATE TABLE last_retroarch_play (
    copy_id TEXT PRIMARY KEY NOT NULL REFERENCES library_entries(id),
    session_id TEXT NOT NULL UNIQUE CHECK (length(session_id) = 32),
    source_sha256 TEXT NOT NULL CHECK (length(source_sha256) = 64),
    page_game_id INTEGER NOT NULL CHECK (page_game_id BETWEEN 1 AND 4294967295),
    ra_hash TEXT NOT NULL CHECK (length(ra_hash) = 32),
    started_at TEXT NOT NULL,
    launch_order INTEGER NOT NULL CHECK (launch_order > 0)
) STRICT, WITHOUT ROWID;
