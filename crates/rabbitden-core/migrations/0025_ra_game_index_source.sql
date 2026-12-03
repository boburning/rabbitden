ALTER TABLE ra_game_index
    ADD COLUMN source_kind TEXT NOT NULL DEFAULT 'offline_capture'
    CHECK (source_kind IN ('offline_capture', 'web_api'));
