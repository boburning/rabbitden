-- Local display choices for achievement notifications. A NULL choice inherits from a
-- broader scope. game_id 0 means every game and an empty device_label means every device.
CREATE TABLE notification_profiles (
    game_id INTEGER NOT NULL CHECK (game_id BETWEEN 0 AND 4294967295),
    -- Matches Rust validation: up to 64 characters, no surrounding Unicode whitespace,
    -- and no control, bidirectional or invisible format characters.
    device_label TEXT NOT NULL CHECK (
        length(device_label) <= 64
        AND instr(CAST(device_label AS BLOB), x'00') = 0
        AND device_label = trim(device_label, char(9, 10, 11, 12, 13, 32, 133, 160, 5760, 8192, 8193, 8194, 8195, 8196, 8197, 8198, 8199, 8200, 8201, 8202, 8232, 8233, 8239, 8287, 12288))
        AND device_label NOT GLOB '*[' || char(1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 127) || char(128) || '-' || char(159) || char(173, 1564, 6158) || char(8203) || '-' || char(8207) || char(8234) || '-' || char(8238) || char(8288) || '-' || char(8303) || char(65279, 65529, 65530, 65531) || ']*'
    ),
    placement TEXT CHECK (
        placement IN (
            'top_left', 'top_center', 'top_right',
            'bottom_left', 'bottom_center', 'bottom_right'
        )
    ),
    size TEXT CHECK (size IN ('small', 'medium', 'large')),
    badge INTEGER CHECK (badge IN (0, 1)),
    text TEXT CHECK (text IN ('title_and_description', 'title_only', 'hidden')),
    sound INTEGER CHECK (sound IN (0, 1)),
    challenge_indicators INTEGER CHECK (challenge_indicators IN (0, 1)),
    measured_progress INTEGER CHECK (measured_progress IN (0, 1)),
    leaderboard_notices INTEGER CHECK (leaderboard_notices IN (0, 1)),
    updated_at TEXT NOT NULL,
    CHECK (
        placement IS NOT NULL OR size IS NOT NULL OR badge IS NOT NULL OR text IS NOT NULL
        OR sound IS NOT NULL OR challenge_indicators IS NOT NULL
        OR measured_progress IS NOT NULL OR leaderboard_notices IS NOT NULL
    ),
    PRIMARY KEY (game_id, device_label)
) STRICT, WITHOUT ROWID;
