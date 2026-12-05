-- Older captures did not retain achievement titles.
ALTER TABLE ra_account_achievement_progress ADD COLUMN source_title TEXT;
