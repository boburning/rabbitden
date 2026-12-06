CREATE TABLE ra_game_checklist_adoptions (
    shelf_id TEXT NOT NULL PRIMARY KEY REFERENCES ra_library_shelves(shelf_id),
    name_at_adoption TEXT NOT NULL,
    source_url TEXT NOT NULL,
    adopted_at TEXT NOT NULL,
    contents TEXT NOT NULL CHECK (json_valid(contents)),
    UNIQUE (name_at_adoption, source_url)
) STRICT, WITHOUT ROWID;
