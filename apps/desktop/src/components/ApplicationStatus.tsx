import { AlertCircle, X } from 'lucide-react';
import { Button } from './ui/button';
import { IndeterminateProgress } from './ui/indeterminate-progress';
import { ScanSummary } from './ScanSummary';
import { useApplication } from '../lib/application-context';
import { folderName } from '../lib/format';

/** Operation feedback stays available across routes, including retained scan warnings. */
export function ApplicationStatus() {
  const { data, visibleError, scanReport, refresh, dismissError, dismissScan } = useApplication();
  const { loading, busy, busyRoot } = data;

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
      {busyRoot && (
        <div className="message scan-message" role="status" aria-live="polite">
          <IndeterminateProgress label="Scanning local files" />
          <div>
            <strong>Scanning {folderName(busyRoot)}…</strong>
            <p>Reading your files in place. Larger collections can take a little longer.</p>
          </div>
        </div>
      )}
      {scanReport && <ScanSummary report={scanReport} onDismiss={dismissScan} />}
    </>
  );
}
