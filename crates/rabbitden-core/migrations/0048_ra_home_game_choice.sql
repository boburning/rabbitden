CREATE TABLE ra_home_game_choice (
    singleton INTEGER PRIMARY KEY NOT NULL CHECK (singleton = 1),
    game_id INTEGER NOT NULL REFERENCES ra_library_game_membership(game_id)
) STRICT;
