CREATE TABLE ra_library_shelves (
    shelf_id TEXT NOT NULL PRIMARY KEY CHECK (
        length(shelf_id) = 32 AND shelf_id NOT GLOB '*[^0-9a-f]*' AND instr(shelf_id, char(0)) = 0
    ),
    name TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 120)
) STRICT, WITHOUT ROWID;

CREATE TABLE ra_library_shelf_games (
    shelf_id TEXT NOT NULL REFERENCES ra_library_shelves(shelf_id),
    game_id INTEGER NOT NULL REFERENCES ra_library_game_membership(game_id),
    position INTEGER NOT NULL CHECK (position > 0),
    removed_at TEXT,
    PRIMARY KEY (shelf_id, game_id),
    UNIQUE (shelf_id, position)
) STRICT, WITHOUT ROWID;

CREATE INDEX ra_library_shelf_visible_games
ON ra_library_shelf_games(shelf_id, position) WHERE removed_at IS NULL;
