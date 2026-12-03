CREATE TABLE save_snapshots (
    sequence INTEGER PRIMARY KEY AUTOINCREMENT,
    id TEXT NOT NULL UNIQUE CHECK (length(id) = 32),
    copy_id TEXT NOT NULL REFERENCES library_entries(id),
    copy_sha256 TEXT NOT NULL CHECK (length(copy_sha256) = 64),
    file_name TEXT NOT NULL CHECK (length(file_name) > 0),
    captured_at TEXT NOT NULL,
    size_bytes INTEGER NOT NULL CHECK (size_bytes BETWEEN 0 AND 8388608),
    sha256 TEXT NOT NULL CHECK (length(sha256) = 64),
    content BLOB NOT NULL CHECK (length(content) = size_bytes)
) STRICT;

CREATE INDEX save_snapshots_copy_sequence ON save_snapshots (copy_id, sequence DESC);
