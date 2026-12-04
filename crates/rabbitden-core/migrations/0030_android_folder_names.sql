-- Retain the provider's last folder name when device access is unavailable.
ALTER TABLE library_roots ADD COLUMN android_display_name TEXT
    CHECK (android_display_name IS NULL OR (
        storage_kind = 'android_document_tree' AND length(android_display_name) > 0
    ));
