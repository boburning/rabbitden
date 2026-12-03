CREATE TABLE ra_copy_hash_observations (
    copy_id TEXT NOT NULL REFERENCES library_entries(id) ON DELETE CASCADE,
    system_id INTEGER NOT NULL,
    file_sha256 TEXT NOT NULL,
    ra_hash TEXT NOT NULL,
    engine_version TEXT NOT NULL,
    observed_at TEXT NOT NULL,
    PRIMARY KEY (copy_id, system_id)
) STRICT, WITHOUT ROWID;

CREATE TABLE ra_catalog_captures (
    system_id INTEGER NOT NULL,
    page_game_id INTEGER NOT NULL,
    title TEXT NOT NULL,
    captured_at TEXT NOT NULL,
    capture_sha256 TEXT NOT NULL,
    PRIMARY KEY (system_id, page_game_id)
) STRICT, WITHOUT ROWID;

CREATE TABLE ra_catalog_hashes (
    system_id INTEGER NOT NULL,
    page_game_id INTEGER NOT NULL,
    ra_hash TEXT NOT NULL,
    labels TEXT NOT NULL,
    PRIMARY KEY (system_id, page_game_id, ra_hash),
    FOREIGN KEY (system_id, page_game_id) REFERENCES ra_catalog_captures(system_id, page_game_id)
        ON DELETE CASCADE
) STRICT, WITHOUT ROWID;

CREATE INDEX ra_catalog_match ON ra_catalog_hashes (system_id, ra_hash, page_game_id);
