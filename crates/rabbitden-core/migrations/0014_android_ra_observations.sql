CREATE TABLE ra_provider_hash_observations (
    copy_id TEXT NOT NULL REFERENCES provider_document_observations(copy_id) ON DELETE CASCADE,
    system_id INTEGER NOT NULL,
    file_sha256 TEXT NOT NULL,
    ra_hash TEXT NOT NULL,
    engine_version TEXT NOT NULL,
    observed_at TEXT NOT NULL,
    PRIMARY KEY (copy_id, system_id)
) STRICT, WITHOUT ROWID;
