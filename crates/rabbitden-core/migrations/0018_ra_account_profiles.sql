CREATE TABLE ra_account_profiles (
    account_ulid TEXT PRIMARY KEY NOT NULL,
    display_name TEXT NOT NULL,
    hardcore_points INTEGER NOT NULL CHECK (hardcore_points BETWEEN 0 AND 4294967295),
    casual_points INTEGER NOT NULL CHECK (casual_points BETWEEN 0 AND 4294967295),
    untracked INTEGER NOT NULL CHECK (untracked IN (0, 1)),
    source_url TEXT NOT NULL,
    fetched_at TEXT NOT NULL,
    response_sha256 TEXT NOT NULL
) STRICT, WITHOUT ROWID;
