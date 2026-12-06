ALTER TABLE last_retroarch_play RENAME TO last_retroarch_play_previous;

CREATE TABLE last_retroarch_play (
    copy_id TEXT PRIMARY KEY NOT NULL REFERENCES library_entries(id),
    session_id TEXT NOT NULL UNIQUE CHECK (length(session_id) = 32),
    source_sha256 TEXT NOT NULL CHECK (length(source_sha256) = 64),
    page_game_id INTEGER NOT NULL CHECK (page_game_id BETWEEN 1 AND 4294967295),
    ra_hash TEXT NOT NULL CHECK (length(ra_hash) = 32),
    started_at TEXT NOT NULL,
    launch_order INTEGER NOT NULL CHECK (launch_order > 0),
    system_id INTEGER NOT NULL DEFAULT 7 CHECK (system_id IN (3, 4, 5, 6, 7))
) STRICT, WITHOUT ROWID;

INSERT INTO last_retroarch_play
    (copy_id, session_id, source_sha256, page_game_id, ra_hash, started_at, launch_order, system_id)
SELECT copy_id, session_id, source_sha256, page_game_id, ra_hash, started_at, launch_order, system_id
FROM last_retroarch_play_previous;

DROP TABLE last_retroarch_play_previous;

CREATE INDEX last_retroarch_play_recent
    ON last_retroarch_play (launch_order DESC, copy_id);
