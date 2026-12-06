ALTER TABLE ra_public_set_routes ADD COLUMN mature_content_seen INTEGER NOT NULL DEFAULT 0
    CHECK (mature_content_seen IN (0, 1));

ALTER TABLE ra_public_set_routes ADD COLUMN photosensitivity_warning_seen INTEGER NOT NULL DEFAULT 0
    CHECK (photosensitivity_warning_seen IN (0, 1));
