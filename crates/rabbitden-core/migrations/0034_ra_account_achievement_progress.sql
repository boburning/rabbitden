ALTER TABLE ra_account_game_progress ADD COLUMN has_achievement_details INTEGER NOT NULL DEFAULT 0
    CHECK (has_achievement_details IN (0, 1));

CREATE TABLE ra_account_achievement_progress (
    account_ulid TEXT NOT NULL,
    game_id INTEGER NOT NULL,
    achievement_id INTEGER NOT NULL CHECK (achievement_id BETWEEN 1 AND 4294967295),
    earned_at TEXT,
    hardcore_earned_at TEXT,
    CHECK (hardcore_earned_at IS NULL OR earned_at IS NOT NULL),
    PRIMARY KEY (account_ulid, game_id, achievement_id),
    FOREIGN KEY (account_ulid, game_id) REFERENCES ra_account_game_progress(account_ulid, game_id)
        ON DELETE CASCADE
) STRICT, WITHOUT ROWID;
