-- Byte observations of selected provider documents, independent of inventory publication.
CREATE TABLE provider_document_observations (
    root_id TEXT NOT NULL REFERENCES library_roots(id),
    document_id BLOB NOT NULL CHECK (length(document_id) > 0 AND length(document_id) % 2 = 0),
    size_bytes INTEGER NOT NULL CHECK (size_bytes >= 0),
    sha256 TEXT NOT NULL CHECK (length(sha256) = 64 AND sha256 NOT GLOB '*[^0123456789abcdef]*'),
    observed_at TEXT NOT NULL,
    PRIMARY KEY (root_id, document_id)
) WITHOUT ROWID;
