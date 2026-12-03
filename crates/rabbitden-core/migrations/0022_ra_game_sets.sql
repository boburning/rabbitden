CREATE TABLE ra_game_set_captures (
    game_id INTEGER PRIMARY KEY CHECK (game_id BETWEEN 1 AND 4294967295),
    captured_at TEXT NOT NULL,
    capture_sha256 TEXT NOT NULL,
    set_count INTEGER NOT NULL CHECK (set_count BETWEEN 0 AND 64)
) STRICT;

CREATE TABLE ra_game_sets (
    game_id INTEGER NOT NULL REFERENCES ra_game_set_captures(game_id) ON DELETE CASCADE,
    set_id INTEGER NOT NULL CHECK (set_id BETWEEN 1 AND 4294967295),
    source_type TEXT NOT NULL CHECK (source_type IN (
        'core', 'bonus', 'challenge', 'specialty', 'exclusive',
        'will_be_bonus', 'will_be_challenge', 'will_be_specialty'
    )),
    title TEXT,
    published_achievements INTEGER NOT NULL CHECK (published_achievements BETWEEN 0 AND 4294967295),
    updated_at TEXT,
    PRIMARY KEY (game_id, set_id)
) STRICT, WITHOUT ROWID;
