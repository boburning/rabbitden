CREATE TABLE ra_game_index (
    system_id INTEGER NOT NULL,
    game_id INTEGER NOT NULL,
    title TEXT NOT NULL,
    published_achievements INTEGER NOT NULL CHECK (published_achievements >= 0),
    achievements_modified_at TEXT,
    icon_path TEXT,
    source_url TEXT NOT NULL,
    captured_at TEXT NOT NULL,
    capture_sha256 TEXT NOT NULL,
    row_sha256 TEXT NOT NULL,
    PRIMARY KEY (system_id, game_id)
) STRICT, WITHOUT ROWID;

CREATE TABLE ra_game_index_hashes (
    system_id INTEGER NOT NULL,
    game_id INTEGER NOT NULL,
    ra_hash TEXT NOT NULL,
    PRIMARY KEY (system_id, game_id, ra_hash),
    FOREIGN KEY (system_id, game_id) REFERENCES ra_game_index(system_id, game_id)
        ON DELETE CASCADE
) STRICT, WITHOUT ROWID;

CREATE INDEX ra_game_owner ON ra_game_index_hashes (system_id, ra_hash, game_id);
