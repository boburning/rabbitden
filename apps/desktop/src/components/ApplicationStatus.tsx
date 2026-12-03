import { AlertCircle, X } from 'lucide-react';
import { useLayoutEffect, useRef } from 'react';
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

function restoreActionFocus(button: HTMLButtonElement | null) {
  if (button && document.activeElement === button) button.closest('main')?.focus();
}

function ScanAction({
  label,
  pending,
  onActivate,
}: {
  label: string;
  pending: boolean;
  onActivate: () => void;
}) {
  const button = useRef<HTMLButtonElement>(null);
  useLayoutEffect(() => {
    const control = button.current;
    return () => restoreActionFocus(control);
  }, []);
  return (
    <Button
      ref={button}
      variant="secondary"
      type="button"
      className="scan-job-action"
      disabled={pending}
      focusableWhenDisabled
      onClick={() => {
        restoreActionFocus(button.current);
        onActivate();
      }}
    >
      {label}
    </Button>
  );
}

/** Active operations and retained scan warnings are available across routes. */
export function ApplicationStatus({ showScanReport }: { showScanReport: boolean }) {
  const {
    client,
    data,
    visibleError,
    scanReport,
    refresh,
    cancelScan,
    retryScan,
    dismissError,
    dismissScan,
  } = useApplication();
  const { refreshing, busy, busyRoot, activeScan, latestScan } = data;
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
            disabled={refreshing || busy}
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
            <ScanAction
              key={`cancel-${activeScan.id}`}
              label="Cancel scan"
              pending={data.cancel.isPending || activeScan.cancelRequested}
              onActivate={() => cancelScan(activeScan.id)}
            />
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
          <ScanAction
            key={`retry-${recovery.id}`}
            label="Retry scan"
            pending={!data.canScan || busy}
            onActivate={() => retryScan(recovery.id)}
          />
        </div>
      )}
      {showScanReport && scanReport && (
        <ScanSummary
          key={`${client.id}:${scanReport.jobId}`}
          report={scanReport}
          onDismiss={dismissScan}
        />
      )}
    </>
  );
}
