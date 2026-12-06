ALTER TABLE last_retroarch_play ADD COLUMN owner_game_id INTEGER CHECK (owner_game_id > 0);
