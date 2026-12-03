CREATE TABLE ra_account_selection (
    singleton INTEGER PRIMARY KEY CHECK (singleton = 1),
    account_ulid TEXT NOT NULL REFERENCES ra_account_profiles(account_ulid)
) STRICT;
