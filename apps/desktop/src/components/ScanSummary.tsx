import type { ScanReport } from '@rabbitden/contracts';
import { useQuery } from '@tanstack/react-query';
import { AlertCircle, CheckCircle2, X } from 'lucide-react';
import { useLayoutEffect, useRef, useState } from 'react';

import { Button } from '@/components/ui/button';

import { useApplication } from '../lib/application-context';
import { errorMessage } from '../lib/errors';
import { displayPath, folderName, formatDate, plural } from '../lib/format';
import { scanIssueQueryOptions } from '../lib/library-queries';
import { IndeterminateProgress } from './ui/indeterminate-progress';

export function ScanSummary({ report, onDismiss }: { report: ScanReport; onDismiss: () => void }) {
  const [issuesOpen, setIssuesOpen] = useState(false);
  return (
    <div className={`message ${report.complete ? 'success-message' : 'warning-message'}`}>
      {report.complete ? <CheckCircle2 size={20} /> : <AlertCircle size={20} />}
      <div>
        <strong role="status">
          {report.complete ? 'Inventory updated' : 'Scan finished with issues'}
        </strong>
        <p>
          {folderName(report.rootPath)} · {formatDate(report.completedAt)}
        </p>
        <p>
          {plural(report.filesScanned, 'file')} read · {report.filesAdded} added ·{' '}
          {report.filesUpdated} changed · {report.filesUnchanged} unchanged
          {report.filesMissing > 0 ? ` · ${report.filesMissing} missing` : ''}
        </p>
        {!report.complete && (
          <p>
            Some files could not be checked. Previously recorded files stay in the library until a
            complete scan confirms their status.
          </p>
        )}
        {report.symlinksSkipped > 0 && (
          <p>{plural(report.symlinksSkipped, 'symbolic link')} skipped.</p>
        )}
        {report.issueCount > 0 && (
          <details
            className="scan-issues"
            onToggle={(event) => setIssuesOpen(event.currentTarget.open)}
          >
            <summary>Review {plural(report.issueCount, 'issue')}</summary>
            {issuesOpen && <ScanIssueDetails report={report} />}
          </details>
        )}
      </div>
      <Button variant="ghost" type="button" onClick={onDismiss} aria-label="Dismiss scan result">
        <X size={18} />
      </Button>
    </div>
  );
}

function ScanIssueDetails({ report }: { report: ScanReport }) {
  const { client } = useApplication();
  const [cursor, setCursor] = useState<string | null>(null);
  const details = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const group = details.current;
    return () => {
      if (group?.contains(document.activeElement)) group.closest('main')?.focus();
    };
  }, []);
  const page = useQuery(
    scanIssueQueryOptions(client, {
      jobId: report.jobId,
      pageSize: 25,
      cursor,
    }),
  );
  return (
    <div
      ref={details}
      className="scan-issue-details"
      role="group"
      aria-label="Scan issue details"
      tabIndex={-1}
    >
      {page.isPending && (
        <div className="scan-issue-loading">
          <IndeterminateProgress label="Loading scan issues" />
          Loading scan issues…
        </div>
      )}
      {page.isError && (
        <ScanIssueReadFailure
          error={page.error}
          retained={page.data !== undefined}
          pending={page.isFetching}
          onRetry={() => void page.refetch()}
        />
      )}
      {page.data && (
        <>
          <p role="status">
            {plural(page.data.issues.length, 'issue')} on this page · {report.issueCount} total
          </p>
          <div
            className="scan-issue-list"
            tabIndex={0}
            role="region"
            aria-label="Scan issues on this page"
          >
            <ul>
              {page.data.issues.map((issue, index) => (
                <li key={`${cursor}:${issue.path}:${issue.code}:${index}`}>
                  <strong>{displayPath(issue.path)}</strong>
                  <span>{issue.message}</span>
                </li>
              ))}
            </ul>
          </div>
        </>
      )}
      <nav className="page-controls scan-issue-controls" aria-label="Scan issue pages">
        <Button
          variant="secondary"
          size="sm"
          type="button"
          disabled={!cursor || page.isFetching}
          focusableWhenDisabled
          onClick={() => setCursor(null)}
        >
          First issue page
        </Button>
        <Button
          variant="secondary"
          size="sm"
          type="button"
          disabled={!page.data?.nextCursor || page.isFetching}
          focusableWhenDisabled
          onClick={() => {
            if (page.data?.nextCursor) setCursor(page.data.nextCursor);
          }}
        >
          Next issue page
        </Button>
      </nav>
    </div>
  );
}

function ScanIssueReadFailure({
  error,
  retained,
  pending,
  onRetry,
}: {
  error: Error;
  retained: boolean;
  pending: boolean;
  onRetry: () => void;
}) {
  const button = useRef<HTMLButtonElement>(null);
  function focusIssues(control: HTMLButtonElement | null) {
    if (control && document.activeElement === control)
      control.closest<HTMLElement>('.scan-issue-details')?.focus();
  }
  useLayoutEffect(() => {
    const control = button.current;
    return () => focusIssues(control);
  }, []);
  return (
    <div className="scan-issue-error" role="alert">
      <p>
        Couldn’t {retained ? 'refresh' : 'load'} scan issues.{' '}
        {retained ? 'Showing the last loaded issues. ' : ''}
        {errorMessage(error)}
      </p>
      <Button
        ref={button}
        variant="secondary"
        size="sm"
        type="button"
        onClick={() => {
          focusIssues(button.current);
          onRetry();
        }}
        disabled={pending}
        focusableWhenDisabled
      >
        Reload scan issues
      </Button>
    </div>
  );
}
