-- Imported identities remain separate from locally observed files.
CREATE TABLE portable_copy_anchors (
    id TEXT PRIMARY KEY NOT NULL,
    root_id TEXT NOT NULL REFERENCES library_roots(id),
    relative_path TEXT NOT NULL,
    UNIQUE (root_id, relative_path)
) STRICT;
