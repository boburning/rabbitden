ALTER TABLE ra_supported_file_captures
ADD COLUMN source_kind TEXT NOT NULL DEFAULT 'offline_capture'
    CHECK (source_kind IN ('offline_capture', 'web_api'));
