CREATE TABLE ra_account_subset_defaults (
    account_ulid TEXT PRIMARY KEY NOT NULL REFERENCES ra_account_profiles(account_ulid),
    include_bonus INTEGER NOT NULL CHECK (include_bonus IN (0, 1))
) STRICT, WITHOUT ROWID;

CREATE TABLE ra_game_subset_choices (
    account_ulid TEXT NOT NULL REFERENCES ra_account_profiles(account_ulid),
    game_id INTEGER NOT NULL CHECK (game_id BETWEEN 1 AND 4294967295),
    set_id INTEGER NOT NULL CHECK (set_id BETWEEN 1 AND 4294967295),
    opted_in INTEGER NOT NULL CHECK (opted_in IN (0, 1)),
    PRIMARY KEY (account_ulid, game_id, set_id)
) STRICT, WITHOUT ROWID;
