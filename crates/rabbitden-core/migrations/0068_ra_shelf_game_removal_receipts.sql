ALTER TABLE ra_library_shelf_games ADD COLUMN removal_id TEXT
    CHECK (removal_id IS NULL OR removed_at IS NOT NULL);
