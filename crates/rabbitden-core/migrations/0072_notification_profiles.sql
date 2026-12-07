-- Local display choices for achievement notifications. A NULL choice inherits from a
-- broader scope. game_id 0 means every game and an empty device_label means every device.
CREATE TABLE notification_profiles (
    game_id INTEGER NOT NULL CHECK (game_id BETWEEN 0 AND 4294967295),
    device_label TEXT NOT NULL CHECK (
        length(CAST(device_label AS BLOB)) <= 256
        AND device_label = trim(device_label)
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
