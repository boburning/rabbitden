CREATE TABLE scan_staged_files (
    job_id TEXT NOT NULL REFERENCES scan_jobs(id),
    relative_path TEXT NOT NULL,
    path TEXT NOT NULL,
    file_name TEXT NOT NULL,
    extension TEXT,
    size_bytes INTEGER NOT NULL CHECK (size_bytes >= 0),
    sha256 TEXT NOT NULL CHECK (length(sha256) = 64),
    PRIMARY KEY (job_id, relative_path)
) STRICT, WITHOUT ROWID;
