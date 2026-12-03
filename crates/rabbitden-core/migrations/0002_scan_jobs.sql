CREATE TABLE scan_jobs (
    sequence INTEGER PRIMARY KEY,
    id TEXT NOT NULL UNIQUE,
    root_path TEXT NOT NULL,
    rebind_root_id TEXT,
    retry_of TEXT REFERENCES scan_jobs(id),
    state TEXT NOT NULL CHECK (state IN ('running', 'completed', 'cancelled', 'interrupted', 'failed')),
    cancel_requested INTEGER NOT NULL DEFAULT 0 CHECK (cancel_requested IN (0, 1)),
    files_examined INTEGER NOT NULL DEFAULT 0 CHECK (files_examined >= 0),
    started_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    error_code TEXT,
    scan_id INTEGER REFERENCES scan_history(id),
    CHECK ((state = 'completed') = (scan_id IS NOT NULL))
) STRICT;

CREATE UNIQUE INDEX one_running_scan_job ON scan_jobs(state) WHERE state = 'running';
