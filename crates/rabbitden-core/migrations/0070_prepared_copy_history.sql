ALTER TABLE prepared_copy_receipts ADD COLUMN recorded_at TEXT NOT NULL DEFAULT '';
ALTER TABLE prepared_copy_receipts ADD COLUMN receipt_json BLOB
    CHECK (receipt_json IS NULL OR length(receipt_json) <= 65536);

CREATE INDEX prepared_copy_history_by_source
    ON prepared_copy_receipts(source_copy_id, recorded_at DESC, output_path DESC)
    WHERE receipt_json IS NOT NULL;
