import { AlertCircle, X } from 'lucide-react';
import type { MouseEvent } from 'react';
import { Button } from './ui/button';
import { IndeterminateProgress } from './ui/indeterminate-progress';
import { ScanSummary } from './ScanSummary';
import { useApplication } from '../lib/application-context';
import { folderName, plural } from '../lib/format';

const recoveryLabels = {
  running: undefined,
  completed: undefined,
  cancelled: 'Scan cancelled',
  interrupted: 'Scan interrupted',
  failed: 'Scan failed',
} as const;

function activate(event: MouseEvent<HTMLButtonElement>, action: () => void) {
  const button = event.currentTarget;
  if (document.activeElement === button) button.closest('main')?.focus();
  action();
}

/** Operation feedback stays available across routes, including retained scan warnings. */
export function ApplicationStatus() {
  const {
    data,
    visibleError,
    scanReport,
    refresh,
    cancelScan,
    retryScan,
    dismissError,
    dismissScan,
  } = useApplication();
  const { loading, busy, busyRoot, activeScan, latestScan } = data;
  const recoveryLabel = latestScan && recoveryLabels[latestScan.state];
  const recovery = !busyRoot && recoveryLabel ? latestScan : undefined;
  const scanLabel = busyRoot
    ? activeScan?.cancelRequested
      ? 'Cancelling scan…'
      : `Scanning ${folderName(busyRoot)}…`
    : recoveryLabel;

  return (
    <>
      {visibleError && (
        <div className="message error-message" role="alert">
          <AlertCircle size={20} />
          <div>
            <strong>We couldn’t finish that operation</strong>
            <p>{visibleError}</p>
          </div>
          <Button
            variant="secondary"
            type="button"
            onClick={() => void refresh()}
            disabled={loading || busy}
          >
            Reload library
          </Button>
          <Button variant="ghost" type="button" onClick={dismissError} aria-label="Dismiss error">
            <X size={18} />
          </Button>
        </div>
      )}
      <span role="status" className="sr-only">
        {scanLabel}
      </span>
      {busyRoot && (
        <div className="message scan-message">
          <IndeterminateProgress label="Scanning local files" />
          <div>
            <strong>{scanLabel}</strong>
            <p>
              {activeScan
                ? `${plural(activeScan.filesExamined, 'file')} examined`
                : 'Opening the selected folder…'}
            </p>
          </div>
          {activeScan && (
            <Button
              key="cancel-scan"
              variant="secondary"
              type="button"
              disabled={data.cancel.isPending || activeScan.cancelRequested}
              onClick={(event) => activate(event, () => cancelScan(activeScan.id))}
            >
              Cancel scan
            </Button>
          )}
        </div>
      )}
      {recovery && (
        <div className="message warning-message">
          <AlertCircle size={20} aria-hidden="true" />
          <div>
            <strong>{scanLabel}</strong>
            <p>{folderName(recovery.rootPath)} · Previous inventory kept</p>
          </div>
          <Button
            key="retry-scan"
            variant="secondary"
            type="button"
            disabled={!data.canScan || busy}
            onClick={(event) => activate(event, () => retryScan(recovery.id))}
          >
            Retry scan
          </Button>
        </div>
      )}
      {scanReport && <ScanSummary report={scanReport} onDismiss={dismissScan} />}
    </>
  );
}
