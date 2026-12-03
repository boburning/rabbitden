-- The latest replacement can be undone only at its committed publication.
CREATE TABLE workspace_replacement (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    revision INTEGER NOT NULL CHECK (revision > 0),
    installed_digest BLOB NOT NULL CHECK (length(installed_digest) = 32),
    previous_digest BLOB NOT NULL CHECK (length(previous_digest) = 32)
) STRICT;
