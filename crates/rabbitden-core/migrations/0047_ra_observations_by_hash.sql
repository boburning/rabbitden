ALTER TABLE ra_copy_hash_observations ADD COLUMN raw_input INTEGER NOT NULL DEFAULT 0 CHECK (raw_input IN (0, 1));

CREATE INDEX ra_raw_observations_by_hash
ON ra_copy_hash_observations (system_id, ra_hash) WHERE raw_input = 1;
