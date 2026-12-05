ALTER TABLE ra_public_system_games ADD COLUMN game_icon_path TEXT
    CHECK (game_icon_path IS NULL OR (
        length(game_icon_path) BETWEEN 13 AND 24
        AND substr(game_icon_path, 1, 8) = '/Images/'
        AND substr(game_icon_path, -4) = '.png'
        AND substr(game_icon_path, 9, length(game_icon_path) - 12) NOT GLOB '*[^0-9]*'
    ));
