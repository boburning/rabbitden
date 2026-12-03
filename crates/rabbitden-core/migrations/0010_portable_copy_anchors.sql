-- Imported identities remain separate from locally observed files.
CREATE TABLE portable_copy_anchors (
    id TEXT PRIMARY KEY NOT NULL,
    root_id TEXT NOT NULL REFERENCES library_roots(id),
    relative_path TEXT NOT NULL,
    UNIQUE (root_id, relative_path)
) STRICT;

-- Root binding can publish inventory without producing a scan report.
CREATE TABLE inventory_publication (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    revision INTEGER NOT NULL CHECK (revision >= 0)
) STRICT;

INSERT INTO inventory_publication (id, revision)
    SELECT 1, coalesce(max(id), 0) FROM scan_history;
