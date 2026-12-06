ALTER TABLE scan_jobs ADD COLUMN target_ntfs_identity BLOB
    CHECK (target_ntfs_identity IS NULL OR length(target_ntfs_identity) = 24);

UPDATE scan_jobs SET target_ntfs_identity = rebind_ntfs_identity
    WHERE rebind_ntfs_identity IS NOT NULL;

ALTER TABLE scan_jobs DROP COLUMN rebind_ntfs_identity;
