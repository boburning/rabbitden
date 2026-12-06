ALTER TABLE ra_library_shelves
ADD COLUMN notes TEXT NOT NULL DEFAULT '' CHECK (length(CAST(notes AS BLOB)) <= 65536);
