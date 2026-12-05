import { useId, useLayoutEffect, useRef, useState, type RefObject } from 'react';

import { Button } from '@/components/ui/button';

import { CopyText } from './CopyText';

export function RetroArchRecoveryFiles({
  paths,
  reportedPath,
  reportedFileUnavailable,
  truncated,
  changed,
  unreadable,
  failed,
  exportDisabled,
  exportMessage,
  onExport,
}: {
  paths: string[];
  reportedPath: string | null;
  reportedFileUnavailable: boolean;
  truncated: boolean;
  changed: number;
  unreadable: number;
  failed: boolean;
  exportDisabled: boolean;
  exportMessage: string | null;
  onExport: ((path: string) => void) | undefined;
}) {
  const summary = useRef<HTMLElement>(null);
  const [engaged, setEngaged] = useState(false);
  const hasNotice =
    reportedPath || reportedFileUnavailable || truncated || changed || unreadable || failed;
  if (!paths.length && !hasNotice && !engaged) return null;

  return (
    <details
      className="ra-session-receipt"
      onToggle={(event) => {
        if (event.currentTarget.open) setEngaged(true);
      }}
    >
      <summary ref={summary} onFocus={() => setEngaged(true)}>
        Save recovery files
      </summary>
      {paths.length > 0 && (
        <ul className="ra-recovery-files">
          {paths.map((path) => (
            <RecoveryFile
              key={path}
              path={path}
              summary={summary}
              exportDisabled={exportDisabled}
              onExport={onExport}
            />
          ))}
        </ul>
      )}
      <div role="status">
        {exportMessage && <p className="ra-recovery-result">{exportMessage}</p>}
        {reportedFileUnavailable && <p>The file reported by the latest session is unavailable.</p>}
        {changed > 0 && <p>Some files failed their saved fingerprint check.</p>}
        {unreadable > 0 && <p>Some recovery files could not be read.</p>}
        {failed && <p>Couldn’t read the recovery files. Open File details again to retry.</p>}
        {truncated && <p>More recovery files may be available in the channel cache.</p>}
        {reportedPath && (
          <>
            <p>Latest session path, awaiting verification</p>
            <p className="path-text">{reportedPath}</p>
          </>
        )}
        {!paths.length && !hasNotice && <p>No recovery files found for this copy.</p>}
      </div>
    </details>
  );
}

function RecoveryFile({
  path,
  summary,
  exportDisabled,
  onExport,
}: {
  path: string;
  summary: RefObject<HTMLElement | null>;
  exportDisabled: boolean;
  onExport: ((path: string) => void) | undefined;
}) {
  const pathId = useId();
  const row = useRef<HTMLLIElement>(null);
  useLayoutEffect(() => {
    const item = row.current;
    const target = summary.current;
    return () => {
      if (target?.isConnected && item?.contains(document.activeElement)) target.focus();
    };
  }, [summary]);
  return (
    <li ref={row}>
      <div className="ra-recovery-path">
        <span className="path-text" id={pathId}>
          {path}
        </span>
        <CopyText value={path} label="recovery file path" />
      </div>
      {onExport && (
        <Button
          type="button"
          size="sm"
          variant="secondary"
          aria-describedby={pathId}
          disabled={exportDisabled}
          focusableWhenDisabled
          onClick={() => onExport(path)}
        >
          Export recovery save
        </Button>
      )}
    </li>
  );
}
