-- Private memories authored by the player. They are local records only and
-- cannot create points, awards, sessions or playtime.
CREATE TABLE memories (
    position INTEGER PRIMARY KEY AUTOINCREMENT CHECK (position > 0),
    memory_id TEXT NOT NULL UNIQUE CHECK (
        length(memory_id) = 32
        AND length(CAST(memory_id AS BLOB)) = 32
        AND memory_id NOT GLOB '*[^0-9a-f]*'
    ),
    -- The calendar day the player chose, not a measured play time.
    day TEXT NOT NULL CHECK (length(day) = 10 AND date(day) IS day),
    game_id INTEGER CHECK (game_id BETWEEN 1 AND 4294967295),
    -- Keep these rules in step with the core title check and migration 0072.
    title TEXT NOT NULL CHECK (
        length(title) BETWEEN 1 AND 120
        AND instr(CAST(title AS BLOB), x'00') = 0
        AND title = trim(title, char(9, 10, 11, 12, 13, 32, 133, 160, 5760, 8192, 8193, 8194, 8195, 8196, 8197, 8198, 8199, 8200, 8201, 8202, 8232, 8233, 8239, 8287, 12288))
        AND title NOT GLOB '*[' || char(1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 127) || char(128) || '-' || char(159) || char(173, 1564, 6158) || char(8203) || '-' || char(8207) || char(8234) || '-' || char(8238) || char(8288) || '-' || char(8303) || char(65279, 65529, 65530, 65531) || ']*'
    ),
    note TEXT NOT NULL CHECK (length(CAST(note AS BLOB)) <= 65536),
    favorite INTEGER NOT NULL CHECK (favorite IN (0, 1)),
    spoiler INTEGER NOT NULL CHECK (spoiler IN (0, 1)),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    image_type TEXT CHECK (image_type IN ('image/png', 'image/jpeg', 'image/webp', 'image/gif')),
    -- The image stays last: SQLite walks a large value's overflow pages to read any
    -- later column, and lists and version checks must not read image bytes.
    image BLOB CHECK (length(image) BETWEEN 1 AND 8388608),
    CHECK ((image IS NULL) = (image_type IS NULL))
) STRICT;

CREATE INDEX memories_by_day ON memories (day DESC, position DESC);
CREATE INDEX memories_by_game ON memories (game_id, day DESC, position DESC)
    WHERE game_id IS NOT NULL;
CREATE INDEX memories_favorites ON memories (day DESC, position DESC) WHERE favorite = 1;
