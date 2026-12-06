CREATE TABLE ra_working_on (
    position INTEGER PRIMARY KEY AUTOINCREMENT CHECK (position > 0),
    account_ulid TEXT NOT NULL REFERENCES ra_account_profiles(account_ulid) ON DELETE CASCADE,
    game_id INTEGER NOT NULL CHECK (game_id BETWEEN 1 AND 4294967295),
    set_id INTEGER NOT NULL CHECK (set_id BETWEEN 1 AND 4294967295),
    achievement_id INTEGER NOT NULL CHECK (achievement_id BETWEEN 1 AND 4294967295),
    UNIQUE (account_ulid, game_id, set_id, achievement_id)
) STRICT;

CREATE INDEX ra_working_on_order
ON ra_working_on (account_ulid, game_id, set_id, position);
