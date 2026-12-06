CREATE TABLE prepared_copy_receipts (
    source_copy_id TEXT NOT NULL REFERENCES library_entries(id) ON DELETE CASCADE,
    output_path TEXT NOT NULL,
    receipt_sha256 TEXT NOT NULL,
    PRIMARY KEY (source_copy_id, output_path)
) STRICT, WITHOUT ROWID;
