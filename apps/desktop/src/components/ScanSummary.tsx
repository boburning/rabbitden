import { Button } from '@/components/ui/button';
import { AlertCircle, CheckCircle2, X } from 'lucide-react';
import type { ScanReport } from '@rabbitden/contracts';
import { folderName, formatDate, plural } from '../lib/format';

export function ScanSummary({ report, onDismiss }: { report: ScanReport; onDismiss: () => void }) {
  return (
    <div
      className={`message ${report.complete ? 'success-message' : 'warning-message'}`}
      role="status"
    >
      {report.complete ? <CheckCircle2 size={20} /> : <AlertCircle size={20} />}
      <div>
        <strong>{report.complete ? 'Inventory updated' : 'Scan finished with issues'}</strong>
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
        {report.issues.length > 0 && (
          <details className="scan-issues">
            <summary>Review {plural(report.issues.length, 'issue')}</summary>
            <ul>
              {report.issues.map((issue, index) => (
                <li key={`${issue.path}-${index}`}>
                  <strong>{issue.path}</strong>
                  <span>{issue.message}</span>
                </li>
              ))}
            </ul>
          </details>
        )}
      </div>
      <Button variant="ghost" type="button" onClick={onDismiss} aria-label="Dismiss scan result">
        <X size={18} />
      </Button>
    </div>
  );
}
