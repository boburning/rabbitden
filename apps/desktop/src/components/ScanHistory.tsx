import type { ScanJob } from '@rabbitden/contracts';
import { useQuery } from '@tanstack/react-query';
import { useId, useRef, useState } from 'react';

import { Button } from '@/components/ui/button';

import { useApplication } from '../lib/application-context';
import { errorMessage } from '../lib/errors';
import { displayPath, formatDate, plural } from '../lib/format';
import { scanJobPageQueryOptions } from '../lib/library-queries';

const jobLabels = {
  running: 'Scanning',
  completed: 'Completed',
  cancelled: 'Cancelled',
  interrupted: 'Interrupted',
  failed: 'Failed',
} satisfies Record<ScanJob['state'], string>;

export function ScanHistory() {
  const [open, setOpen] = useState(false);
  return (
    <details
      className="recovery-section scan-history"
      onToggle={(event) => setOpen(event.currentTarget.open)}
    >
      <summary>Scan history</summary>
      {open && <ScanHistoryPage />}
    </details>
  );
}

function ScanHistoryPage() {
  const { client } = useApplication();
  const [position, setPosition] = useState<{
    cursor: string | null;
    number: number;
    hasNavigated: boolean;
  }>({
    cursor: null,
    number: 1,
    hasNavigated: false,
  });
  const feedback = useRef<HTMLParagraphElement>(null);
  const page = useQuery(scanJobPageQueryOptions(client, { pageSize: 20, cursor: position.cursor }));
  const next = page.data?.nextCursor;
  const attemptCount = page.data?.jobs.length ?? 0;

  return (
    <>
      <p ref={feedback} role="status" className="scan-history-feedback" tabIndex={-1}>
        {page.isPending
          ? 'Loading scan history…'
          : page.data &&
            (attemptCount === 0
              ? 'No scan attempts yet.'
              : `Page ${position.number} · ${plural(attemptCount, 'attempt')}`)}
      </p>
      {page.isError && (
        <div className="scan-history-failure">
          <p role="alert">{errorMessage(page.error)}</p>
          <Button
            variant="secondary"
            size="sm"
            disabled={page.isFetching}
            focusableWhenDisabled
            onClick={() => {
              feedback.current?.focus();
              void page.refetch();
            }}
          >
            Reload scan history
          </Button>
        </div>
      )}
      {attemptCount > 0 && (
        <ul className="scan-history-list" aria-label="Scan attempts on this page">
          {page.data?.jobs.map((job) => (
            <ScanHistoryRow key={job.id} job={job} />
          ))}
        </ul>
      )}
      {(position.hasNavigated || next) && (
        <nav className="page-controls" aria-label="Scan history pages">
          <Button
            variant="secondary"
            size="sm"
            disabled={!position.cursor || page.isFetching}
            focusableWhenDisabled
            onClick={() => setPosition({ cursor: null, number: 1, hasNavigated: true })}
          >
            Newest attempts
          </Button>
          <Button
            variant="secondary"
            size="sm"
            disabled={!next || page.isFetching}
            focusableWhenDisabled
            onClick={() => {
              if (next)
                setPosition({ cursor: next, number: position.number + 1, hasNavigated: true });
            }}
          >
            Older attempts
          </Button>
        </nav>
      )}
    </>
  );
}

function ScanHistoryRow({ job }: { job: ScanJob }) {
  const { data, retryScan } = useApplication();
  const description = useId();
  return (
    <li>
      <div id={description}>
        <code>{displayPath(job.rootPath)}</code>
        <p>
          {jobLabels[job.state]} · {formatDate(job.updatedAt)} · {plural(job.filesExamined, 'file')}{' '}
          examined
        </p>
      </div>
      {job.state !== 'running' && job.state !== 'completed' && (
        <Button
          variant="secondary"
          size="sm"
          aria-describedby={description}
          disabled={!data.canScan || data.busy}
          focusableWhenDisabled
          onClick={() => retryScan(job)}
        >
          Retry scan
        </Button>
      )}
    </li>
  );
}
