ALTER TABLE ra_game_set_captures
    ADD COLUMN source_kind TEXT NOT NULL DEFAULT 'offline_capture'
    CHECK (source_kind IN ('offline_capture', 'web_api'));
