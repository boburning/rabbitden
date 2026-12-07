CREATE TABLE ra_working_on_order_tokens (
    account_ulid TEXT NOT NULL REFERENCES ra_account_profiles(account_ulid) ON DELETE CASCADE,
    game_id INTEGER NOT NULL CHECK (game_id BETWEEN 1 AND 4294967295),
    set_id INTEGER NOT NULL CHECK (set_id BETWEEN 1 AND 4294967295),
    order_token TEXT NOT NULL CHECK (length(order_token) = 32),
    PRIMARY KEY (account_ulid, game_id, set_id)
) STRICT, WITHOUT ROWID;
