CREATE TABLE practice_plans (
    id TEXT PRIMARY KEY NOT NULL CHECK (length(id) = 32),
    snapshot_id TEXT NOT NULL REFERENCES save_snapshots(id),
    title TEXT NOT NULL CHECK (length(CAST(title AS BLOB)) BETWEEN 1 AND 320),
    created_at TEXT NOT NULL
) STRICT, WITHOUT ROWID;

CREATE INDEX practice_plans_snapshot ON practice_plans (snapshot_id);

CREATE TABLE practice_attempts (
    plan_id TEXT NOT NULL REFERENCES practice_plans(id) ON DELETE CASCADE,
    attempt INTEGER NOT NULL CHECK (attempt > 0),
    notes TEXT NOT NULL CHECK (length(CAST(notes AS BLOB)) BETWEEN 1 AND 65536),
    recorded_at TEXT NOT NULL,
    PRIMARY KEY (plan_id, attempt)
) STRICT, WITHOUT ROWID;
