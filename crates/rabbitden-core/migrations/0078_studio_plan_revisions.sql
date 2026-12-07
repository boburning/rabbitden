CREATE TABLE studio_plan_revisions (
    project_id TEXT NOT NULL REFERENCES studio_projects(project_id) ON DELETE CASCADE,
    revision INTEGER NOT NULL CHECK (revision > 0),
    coverage TEXT CHECK (length(CAST(coverage AS BLOB)) BETWEEN 1 AND 65536),
    open_questions TEXT CHECK (length(CAST(open_questions AS BLOB)) BETWEEN 1 AND 65536),
    updated_at TEXT NOT NULL,
    PRIMARY KEY (project_id, revision)
) STRICT, WITHOUT ROWID;

INSERT INTO studio_plan_revisions (project_id, revision, coverage, open_questions, updated_at)
SELECT project_id, 1, coverage, open_questions, updated_at FROM studio_project_plans;

DROP TABLE studio_project_plans;
