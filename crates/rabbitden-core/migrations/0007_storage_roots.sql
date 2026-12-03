-- A logical library root may use a desktop path or a provider document tree.
ALTER TABLE library_roots RENAME COLUMN path TO locator;
ALTER TABLE library_roots ADD COLUMN storage_kind TEXT NOT NULL DEFAULT 'desktop_directory'
    CHECK (storage_kind IN ('desktop_directory', 'android_document_tree'));
