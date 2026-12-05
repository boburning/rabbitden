CREATE TABLE ra_player_goals (
    account_ulid TEXT NOT NULL REFERENCES ra_account_profiles(account_ulid) ON DELETE CASCADE,
    game_id INTEGER NOT NULL CHECK (game_id BETWEEN 1 AND 4294967295),
    set_id INTEGER NOT NULL CHECK (set_id BETWEEN 1 AND 4294967295),
    kind TEXT NOT NULL CHECK (kind IN ('beat', 'complete', 'master')),
    mode TEXT NOT NULL CHECK (mode IN ('casual', 'hardcore')),
    CHECK (kind != 'complete' OR mode = 'casual'),
    CHECK (kind != 'master' OR mode = 'hardcore'),
    PRIMARY KEY (account_ulid, game_id)
) STRICT, WITHOUT ROWID;
