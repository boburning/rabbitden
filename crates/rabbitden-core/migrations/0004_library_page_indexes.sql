DROP INDEX library_entries_root;

CREATE INDEX library_entries_path ON library_entries (path, id);
CREATE INDEX library_entries_root_path ON library_entries (root_id, path, id);
CREATE INDEX library_entries_availability_path ON library_entries (availability, path, id);
CREATE INDEX library_entries_root_availability_path ON library_entries (root_id, availability, path, id);
