CREATE INDEX completed_rebind_by_root ON scan_jobs(rebind_root_id, sequence)
    WHERE state = 'completed' AND rebind_root_id IS NOT NULL;
