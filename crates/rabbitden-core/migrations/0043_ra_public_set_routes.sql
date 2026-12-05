CREATE TABLE ra_public_set_routes (
    game_id INTEGER NOT NULL CHECK (game_id BETWEEN 1 AND 4294967295),
    set_id INTEGER NOT NULL CHECK (set_id BETWEEN 1 AND 4294967295),
    backing_game_id INTEGER NOT NULL CHECK (backing_game_id BETWEEN 1 AND 4294967295),
    system_id INTEGER NOT NULL CHECK (system_id BETWEEN 1 AND 4294967295),
    game_title TEXT NOT NULL,
    source_url TEXT NOT NULL,
    captured_at TEXT NOT NULL,
    page_sha256 TEXT NOT NULL CHECK (length(page_sha256) = 64),
    memberships TEXT NOT NULL,
    PRIMARY KEY (game_id, set_id)
) STRICT, WITHOUT ROWID;

CREATE INDEX ra_public_set_routes_backing_idx
    ON ra_public_set_routes (backing_game_id, game_id, set_id);
