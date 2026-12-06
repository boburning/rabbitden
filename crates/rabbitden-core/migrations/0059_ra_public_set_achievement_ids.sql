ALTER TABLE ra_public_set_routes
ADD COLUMN published_achievement_ids TEXT CHECK (
    published_achievement_ids IS NULL OR (
        length(published_achievement_ids) <= 2097152
        AND json_valid(published_achievement_ids)
        AND json_type(published_achievement_ids) = 'array'
    )
);
