-- Inventory is local metadata. Source files are never updated by this schema.
CREATE TABLE library_roots (
    id TEXT PRIMARY KEY NOT NULL,
    path TEXT UNIQUE NOT NULL,
    added_at TEXT NOT NULL,
    last_scanned_at TEXT
);

CREATE TABLE library_entries (
    id TEXT PRIMARY KEY NOT NULL,
    root_id TEXT NOT NULL REFERENCES library_roots(id),
    path TEXT NOT NULL,
    relative_path TEXT NOT NULL,
    file_name TEXT NOT NULL,
    extension TEXT,
    size_bytes INTEGER NOT NULL CHECK (size_bytes >= 0),
    sha256 TEXT NOT NULL CHECK (length(sha256) = 64),
    compatibility TEXT NOT NULL DEFAULT 'not_checked' CHECK (compatibility = 'not_checked'),
    availability TEXT NOT NULL CHECK (availability IN ('present', 'missing')),
    first_seen_at TEXT NOT NULL,
    scanned_at TEXT NOT NULL,
    seen_in_scan TEXT NOT NULL,
    UNIQUE(root_id, relative_path)
);

CREATE INDEX library_entries_root ON library_entries(root_id);

CREATE TABLE scan_history (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    root_id TEXT NOT NULL REFERENCES library_roots(id),
    completed_at TEXT NOT NULL,
    report_json TEXT NOT NULL
);
