ALTER TABLE library_roots ADD COLUMN windows_ntfs_identity BLOB
    CHECK (windows_ntfs_identity IS NULL OR (
        storage_kind = 'desktop_directory' AND length(windows_ntfs_identity) = 24
    ));
