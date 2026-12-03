ALTER TABLE scan_jobs ADD COLUMN refresh_root_id TEXT
    CHECK (refresh_root_id IS NULL OR rebind_root_id IS NULL);
