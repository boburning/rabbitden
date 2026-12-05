ALTER TABLE ra_account_achievement_progress ADD COLUMN source_type TEXT
    CHECK (source_type IN ('no_type', 'progression', 'win_condition', 'missable'));
