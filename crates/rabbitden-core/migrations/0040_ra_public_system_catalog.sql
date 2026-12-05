CREATE TABLE ra_public_system_catalog (
    system_id INTEGER NOT NULL CHECK (system_id BETWEEN 1 AND 4294967295),
    system_name TEXT NOT NULL,
    source_url TEXT NOT NULL,
    captured_at TEXT NOT NULL,
    capture_sha256 TEXT NOT NULL CHECK (length(capture_sha256) = 64),
    game_count INTEGER NOT NULL CHECK (game_count BETWEEN 0 AND 3200),
    pages TEXT NOT NULL,
    PRIMARY KEY (system_id)
) STRICT, WITHOUT ROWID;

CREATE TABLE ra_public_system_games (
    system_id INTEGER NOT NULL REFERENCES ra_public_system_catalog(system_id) ON DELETE CASCADE,
    game_id INTEGER NOT NULL CHECK (game_id BETWEEN 1 AND 4294967295),
    title TEXT NOT NULL,
    search_title TEXT NOT NULL,
    published_achievements INTEGER NOT NULL CHECK (published_achievements BETWEEN 0 AND 4294967295),
    PRIMARY KEY (system_id, game_id)
) STRICT, WITHOUT ROWID;
