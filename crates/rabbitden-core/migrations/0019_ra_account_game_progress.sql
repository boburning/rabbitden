CREATE TABLE ra_account_game_progress (
    account_ulid TEXT NOT NULL,
    game_id INTEGER NOT NULL,
    system_id INTEGER NOT NULL,
    title TEXT NOT NULL,
    published_achievements INTEGER NOT NULL CHECK (published_achievements BETWEEN 0 AND 4294967295),
    unlocked_achievements INTEGER NOT NULL CHECK (unlocked_achievements BETWEEN 0 AND 4294967295),
    hardcore_unlocks INTEGER NOT NULL CHECK (hardcore_unlocks BETWEEN 0 AND 4294967295),
    award_kind TEXT CHECK (award_kind IN ('mastered', 'completed', 'beaten-hardcore', 'beaten-softcore')),
    awarded_at TEXT,
    source_url TEXT NOT NULL,
    fetched_at TEXT NOT NULL,
    response_sha256 TEXT NOT NULL,
    CHECK ((award_kind IS NULL) = (awarded_at IS NULL)),
    PRIMARY KEY (account_ulid, game_id)
) STRICT, WITHOUT ROWID;
