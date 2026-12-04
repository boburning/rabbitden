-- Provider listings describe visible files. Byte fingerprints remain separate.
CREATE TABLE android_inventory_files (
    root_id TEXT NOT NULL REFERENCES library_roots(id),
    document_id BLOB NOT NULL CHECK (length(document_id) > 0 AND length(document_id) % 2 = 0),
    display_name TEXT COLLATE NOCASE NOT NULL CHECK (length(display_name) > 0),
    declared_size INTEGER CHECK (declared_size >= 0),
    PRIMARY KEY (root_id, document_id)
) STRICT, WITHOUT ROWID;

CREATE INDEX android_inventory_files_page
    ON android_inventory_files(root_id, display_name, document_id);
