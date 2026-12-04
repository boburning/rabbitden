CREATE INDEX last_retroarch_play_recent
    ON last_retroarch_play (launch_order DESC, copy_id);
