CREATE TABLE ra_library_game_membership (
    game_id INTEGER NOT NULL CHECK (game_id BETWEEN 1 AND 4294967295),
    system_id INTEGER NOT NULL CHECK (system_id BETWEEN 1 AND 4294967295),
    title TEXT NOT NULL,
    saved_at TEXT NOT NULL,
    source_url TEXT NOT NULL,
    captured_at TEXT NOT NULL,
    page_sha256 TEXT NOT NULL CHECK (length(page_sha256) = 64),
    removed_at TEXT,
    removal_id TEXT CHECK (removal_id IS NULL OR length(removal_id) = 32),
    CHECK ((removed_at IS NULL) = (removal_id IS NULL)),
    PRIMARY KEY (game_id)
) STRICT, WITHOUT ROWID;
