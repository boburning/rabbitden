CREATE TABLE ra_public_system_catalog_next (
    system_id INTEGER NOT NULL CHECK (system_id BETWEEN 1 AND 4294967295),
    system_name TEXT NOT NULL,
    source_url TEXT NOT NULL,
    captured_at TEXT NOT NULL,
    capture_sha256 TEXT NOT NULL CHECK (length(capture_sha256) = 64),
    game_count INTEGER NOT NULL CHECK (game_count BETWEEN 0 AND 4294967295),
    pages TEXT NOT NULL,
    PRIMARY KEY (system_id)
) STRICT, WITHOUT ROWID;

CREATE TABLE ra_public_system_games_next (
    system_id INTEGER NOT NULL REFERENCES ra_public_system_catalog_next(system_id) ON DELETE CASCADE,
    game_id INTEGER NOT NULL CHECK (game_id BETWEEN 1 AND 4294967295),
    title TEXT NOT NULL,
    search_title TEXT NOT NULL,
    published_achievements INTEGER NOT NULL CHECK (published_achievements BETWEEN 0 AND 4294967295),
    PRIMARY KEY (system_id, game_id)
) STRICT, WITHOUT ROWID;

INSERT INTO ra_public_system_catalog_next SELECT * FROM ra_public_system_catalog;
INSERT INTO ra_public_system_games_next SELECT * FROM ra_public_system_games;

DROP TABLE ra_public_system_games;
DROP TABLE ra_public_system_catalog;
ALTER TABLE ra_public_system_catalog_next RENAME TO ra_public_system_catalog;
ALTER TABLE ra_public_system_games_next RENAME TO ra_public_system_games;
