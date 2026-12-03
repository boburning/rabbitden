-- Keep prior published diagnostics, including reports from before durable jobs.
CREATE UNIQUE INDEX scan_jobs_history ON scan_jobs(scan_id) WHERE scan_id IS NOT NULL;

-- Negative sequence values keep reconstructed pre-job history before existing
-- attempts, so a current running worker remains discoverable for recovery.
INSERT INTO scan_jobs (sequence, id, root_path, state, files_examined, started_at, updated_at, scan_id)
SELECT scan_history.id - (SELECT max(id) + 1 FROM scan_history),
       lower(hex(randomblob(16))),
       report_json ->> '$.rootPath',
       'completed',
       -- Traversal/root issues were recorded without examining a file. Rebuild
       -- only the file counter; retain every issue below and existing jobs as-is.
       (report_json ->> '$.filesScanned') + (
           SELECT count(*) FROM json_each(scan_history.report_json, '$.issues')
           WHERE value ->> '$.code' IN (
               'unsupported_path', 'outside_root', 'file_unreadable',
               'file_changed', 'size_not_representable'
           )
       ),
       report_json ->> '$.startedAt',
       completed_at,
       scan_history.id
FROM scan_history
WHERE NOT EXISTS (SELECT 1 FROM scan_jobs WHERE scan_id = scan_history.id);

CREATE TABLE scan_issues (
    sequence INTEGER PRIMARY KEY AUTOINCREMENT,
    job_id TEXT NOT NULL REFERENCES scan_jobs(id),
    path TEXT NOT NULL,
    code TEXT NOT NULL,
    message TEXT NOT NULL
) STRICT;

CREATE INDEX scan_issues_job_sequence ON scan_issues(job_id, sequence);

INSERT INTO scan_issues (job_id, path, code, message)
SELECT job.id, issue.value ->> '$.path', issue.value ->> '$.code', issue.value ->> '$.message'
FROM scan_history AS history
JOIN scan_jobs AS job ON job.scan_id = history.id
JOIN json_each(history.report_json, '$.issues') AS issue
ORDER BY history.id, CAST(issue.key AS INTEGER);

UPDATE scan_history
SET report_json = json_remove(
    json_set(report_json,
        '$.jobId', (SELECT id FROM scan_jobs WHERE scan_id = scan_history.id),
        '$.issueCount', json_array_length(report_json, '$.issues')),
    '$.issues');
