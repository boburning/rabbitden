CREATE TABLE ra_game_checklist_revisions (
    shelf_id TEXT NOT NULL REFERENCES ra_game_checklist_adoptions(shelf_id),
    revision INTEGER NOT NULL CHECK (revision BETWEEN 2 AND 4294967295),
    source_url TEXT NOT NULL,
    adopted_at TEXT NOT NULL,
    contents TEXT NOT NULL CHECK (json_valid(contents)),
    PRIMARY KEY (shelf_id, revision)
) STRICT, WITHOUT ROWID;
