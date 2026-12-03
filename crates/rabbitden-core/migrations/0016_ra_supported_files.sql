CREATE TABLE ra_supported_file_captures (
    game_id INTEGER PRIMARY KEY NOT NULL,
    captured_at TEXT NOT NULL,
    capture_sha256 TEXT NOT NULL
) STRICT;

CREATE TABLE ra_supported_files (
    game_id INTEGER NOT NULL REFERENCES ra_supported_file_captures(game_id) ON DELETE CASCADE,
    ra_hash TEXT NOT NULL,
    name TEXT NOT NULL,
    labels TEXT NOT NULL,
    patch_url TEXT,
    has_patch_reference INTEGER NOT NULL CHECK (has_patch_reference IN (0, 1)),
    CHECK (has_patch_reference = 1 OR patch_url IS NULL),
    PRIMARY KEY (game_id, ra_hash)
) STRICT, WITHOUT ROWID;
