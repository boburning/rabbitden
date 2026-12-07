ALTER TABLE prepared_copy_receipts ADD COLUMN output_copy_id TEXT
    REFERENCES library_entries(id) ON DELETE SET NULL;

CREATE UNIQUE INDEX prepared_copy_receipt_output_ids ON prepared_copy_receipts(output_copy_id)
    WHERE output_copy_id IS NOT NULL;
