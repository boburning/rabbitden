-- A copy identity belongs to the workspace. Provider document IDs remain scoped access keys.
CREATE TABLE provider_document_observations_with_ids (
    root_id TEXT NOT NULL REFERENCES library_roots(id),
    document_id BLOB NOT NULL CHECK (length(document_id) > 0 AND length(document_id) % 2 = 0),
    copy_id TEXT NOT NULL UNIQUE CHECK (
        length(CAST(copy_id AS BLOB)) = 32 AND instr(copy_id, char(0)) = 0
        AND copy_id NOT GLOB '*[^0123456789abcdef]*'
    ),
    size_bytes INTEGER NOT NULL CHECK (size_bytes >= 0),
    sha256 TEXT NOT NULL CHECK (length(sha256) = 64 AND sha256 NOT GLOB '*[^0123456789abcdef]*'),
    observed_at TEXT NOT NULL,
    PRIMARY KEY (root_id, document_id)
) STRICT, WITHOUT ROWID;

INSERT INTO provider_document_observations_with_ids
    (root_id, document_id, copy_id, size_bytes, sha256, observed_at)
SELECT root_id, document_id, lower(hex(randomblob(16))), size_bytes, sha256, observed_at
FROM provider_document_observations;

DROP TABLE provider_document_observations;
ALTER TABLE provider_document_observations_with_ids RENAME TO provider_document_observations;
