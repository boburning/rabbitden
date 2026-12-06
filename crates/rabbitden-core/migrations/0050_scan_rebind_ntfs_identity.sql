ALTER TABLE scan_jobs ADD COLUMN rebind_ntfs_identity BLOB
    CHECK (rebind_ntfs_identity IS NULL OR (
        rebind_root_id IS NOT NULL AND length(rebind_ntfs_identity) = 24
    ));
