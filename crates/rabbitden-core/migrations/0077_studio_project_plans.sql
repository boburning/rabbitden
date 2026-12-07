CREATE TABLE studio_project_plans (
    project_id TEXT PRIMARY KEY NOT NULL REFERENCES studio_projects(project_id) ON DELETE CASCADE,
    coverage TEXT CHECK (length(CAST(coverage AS BLOB)) BETWEEN 1 AND 65536),
    open_questions TEXT CHECK (length(CAST(open_questions AS BLOB)) BETWEEN 1 AND 65536),
    updated_at TEXT NOT NULL,
    CHECK (coverage IS NOT NULL OR open_questions IS NOT NULL)
) STRICT, WITHOUT ROWID;
