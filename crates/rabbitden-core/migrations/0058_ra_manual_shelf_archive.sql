ALTER TABLE ra_library_shelves ADD COLUMN archived INTEGER NOT NULL DEFAULT 0 CHECK (archived IN (0, 1));

CREATE INDEX ra_library_shelves_archived_id ON ra_library_shelves (archived, shelf_id);
