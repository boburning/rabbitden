CREATE TABLE workspace_launch_mode (
    singleton INTEGER PRIMARY KEY CHECK (singleton = 1),
    mode TEXT NOT NULL CHECK (mode IN ('casual', 'hardcore'))
) STRICT;

CREATE TABLE game_launch_modes (
    game_id INTEGER PRIMARY KEY CHECK (game_id BETWEEN 1 AND 4294967295),
    mode TEXT NOT NULL CHECK (mode IN ('casual', 'hardcore'))
) STRICT;
