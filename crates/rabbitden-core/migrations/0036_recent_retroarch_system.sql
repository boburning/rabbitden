-- Existing verified desktop play rows came from the NES/Famicom profile.
ALTER TABLE last_retroarch_play
ADD COLUMN system_id INTEGER NOT NULL DEFAULT 7 CHECK (system_id IN (4, 7));
