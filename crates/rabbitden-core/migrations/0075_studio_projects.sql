CREATE TABLE studio_projects (
    project_id TEXT PRIMARY KEY NOT NULL
        CHECK (length(project_id) = 32 AND project_id NOT GLOB '*[^0-9a-f]*'),
    title TEXT NOT NULL CHECK (length(title) BETWEEN 1 AND 120),
    system_id INTEGER CHECK (system_id BETWEEN 1 AND 4294967295),
    game_id INTEGER CHECK (game_id BETWEEN 1 AND 4294967295),
    set_id INTEGER CHECK (set_id BETWEEN 1 AND 4294967295),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    archived_at TEXT,
    CHECK (set_id IS NULL OR game_id IS NOT NULL)
) STRICT, WITHOUT ROWID;

CREATE INDEX studio_projects_archive_page
    ON studio_projects ((archived_at IS NOT NULL), project_id);
