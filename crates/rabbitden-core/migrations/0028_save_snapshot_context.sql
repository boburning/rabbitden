ALTER TABLE save_snapshots
ADD COLUMN context TEXT CHECK (context IS NULL OR json_valid(context));
