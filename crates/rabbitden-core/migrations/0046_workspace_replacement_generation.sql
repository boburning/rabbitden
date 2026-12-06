-- A watch belongs to the workspace state that existed when it started.
ALTER TABLE inventory_publication
ADD COLUMN replacement_generation INTEGER NOT NULL DEFAULT 0 CHECK (replacement_generation >= 0);
