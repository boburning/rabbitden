CREATE TABLE ra_game_wrap_ups (
    position INTEGER PRIMARY KEY AUTOINCREMENT CHECK (position > 0),
    account_ulid TEXT NOT NULL REFERENCES ra_account_profiles(account_ulid) ON DELETE CASCADE,
    game_id INTEGER NOT NULL CHECK (game_id BETWEEN 1 AND 4294967295),
    entry_id TEXT NOT NULL CHECK (
        length(entry_id) = 32
        AND length(CAST(entry_id AS BLOB)) = 32
        AND entry_id NOT GLOB '*[^0-9a-f]*'
    ),
    saved_at TEXT NOT NULL,
    left_off TEXT NOT NULL CHECK (length(CAST(left_off AS BLOB)) <= 65536),
    next_step TEXT NOT NULL CHECK (length(CAST(next_step AS BLOB)) <= 65536),
    CHECK (length(CAST(left_off AS BLOB)) > 0 OR length(CAST(next_step AS BLOB)) > 0),
    UNIQUE (entry_id)
) STRICT;

CREATE INDEX ra_game_wrap_ups_order ON ra_game_wrap_ups (account_ulid, game_id, position DESC);
