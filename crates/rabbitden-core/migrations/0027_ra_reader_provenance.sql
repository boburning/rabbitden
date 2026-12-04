-- Existing observations were produced without a recorded reader/validator revision.
-- Keep their evidence, but require a new check before using it as current identity.
ALTER TABLE ra_copy_hash_observations ADD COLUMN reader_version TEXT NOT NULL DEFAULT '';
ALTER TABLE ra_copy_hash_observations ADD COLUMN validator_version TEXT NOT NULL DEFAULT '';
ALTER TABLE ra_provider_hash_observations ADD COLUMN reader_version TEXT NOT NULL DEFAULT '';
ALTER TABLE ra_provider_hash_observations ADD COLUMN validator_version TEXT NOT NULL DEFAULT '';
