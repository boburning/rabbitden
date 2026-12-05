import type { LibraryRoot, ScanJob, ScanReport } from '@rabbitden/contracts';
import { useNavigate, useRouter } from '@tanstack/react-router';
import { createContext, useContext, useState } from 'react';

import type { ApplicationClient } from './application-client';
import { samplePreviewClient } from './application-client';
import { ApplicationClientContext } from './client-context';
import { errorMessage } from './errors';
import { type ScanRequest, useLibraryData } from './library-queries';

interface ApplicationContextValue {
  client: ApplicationClient;
  data: ReturnType<typeof useLibraryData>;
  visibleError: string | null;
  scanReport: ScanReport | null;
  addFolder: () => void;
  refreshRoot: (root: LibraryRoot) => void;
  locateFolder: (root: LibraryRoot) => void;
  rescanAllFolders: () => void;
  cancelScan: (jobId: string) => void;
  retryScan: (job: Pick<ScanJob, 'id' | 'rootPath'>) => void;
  refresh: () => Promise<void>;
  exploreSamples: () => void;
  leaveSamples: () => void;
  dismissError: () => void;
  dismissScan: () => void;
  showLastScan: () => void;
}

export const ApplicationContext = createContext<ApplicationContextValue | null>(null);

/** The app root coordinates user actions; Query remains the sole owner of library data. */
export function useApplicationController(): ApplicationContextValue {
  const [previewSamples, setPreviewSamples] = useState(false);
  const [dismissedError, setDismissedError] = useState<string | null>(null);
  const [dismissedScan, setDismissedScan] = useState<string | null>(null);
  const navigate = useNavigate();
  const router = useRouter();
  const initialClient = useContext(ApplicationClientContext);
  const preview = initialClient.environment === 'preview';
  const client = preview && previewSamples ? samplePreviewClient : initialClient;
  const data = useLibraryData(client);
  const { overview, busy, busyRoot, canScan } = data;
  const currentError = data.error ? errorMessage(data.error) : null;
  const scanKey = overview.lastScan?.jobId ?? null;

  async function refresh() {
    if (busy) return;
    setDismissedError(null);
    setDismissedScan(null);
    await data.reload();
  }

  function resetScanFeedback() {
    data.scan.reset();
    data.reconcile.reset();
    data.retry.reset();
    data.cancel.reset();
    setDismissedError(null);
    setDismissedScan(scanKey);
  }

  function selectFolderAfterScan() {
    const origin = router.history.location;
    return (report: ScanReport) => {
      // The inventory refresh has settled. Keep any navigation made while the scan ran.
      if (router.history.location === origin) {
        void navigate({ to: '/library', search: { folder: report.rootId } });
      }
    };
  }

  function scanLocation(request: ScanRequest, onSuccess = selectFolderAfterScan()) {
    if (!canScan || busy) return;
    resetScanFeedback();
    data.scan.mutate(request, { onSuccess });
  }

  function refreshRoot(root: LibraryRoot) {
    scanLocation({ kind: 'root', rootId: root.id, rootPath: root.path });
  }

  function rescanAllFolders() {
    if (!canScan || busy || !client.reconcileFolders || overview.roots.length === 0) return;
    resetScanFeedback();
    data.reconcile.mutate();
  }

  function scanFromPicker(request: (path: string) => ScanRequest, title?: string) {
    if (!canScan || busy) return;
    setDismissedError(null);
    const onScanSuccess = selectFolderAfterScan();
    data.picker.mutate(title, {
      onSuccess: (path) => {
        if (path) scanLocation(request(path), onScanSuccess);
      },
    });
  }

  function addFolder() {
    scanFromPicker((rootPath) => ({ kind: 'path', rootPath }));
  }

  function locateFolder(root: LibraryRoot) {
    if (!client.rebindRoot) return;
    scanFromPicker(
      (rootPath) => ({ kind: 'rebind', rootId: root.id, reviewedPath: root.path, rootPath }),
      'Choose the folder’s new location',
    );
  }

  function cancelScan(jobId: string) {
    if (data.activeScan?.id !== jobId || data.activeScan.cancelRequested || data.cancel.isPending)
      return;
    setDismissedError(null);
    data.cancel.mutate(jobId);
  }

  function retryScan(job: Pick<ScanJob, 'id' | 'rootPath'>) {
    if (!canScan || busy) return;
    resetScanFeedback();
    data.retry.mutate(job, { onSuccess: selectFolderAfterScan() });
  }

  function exploreSamples() {
    if (!preview) return;
    setPreviewSamples(true);
    void navigate({ to: '/library', search: {} });
  }

  function leaveSamples() {
    setPreviewSamples(false);
    void navigate({ to: '/library', search: {} });
  }

  return {
    client,
    data,
    visibleError: currentError === dismissedError ? null : currentError,
    scanReport: !busyRoot && scanKey !== dismissedScan ? overview.lastScan : null,
    addFolder,
    refreshRoot,
    locateFolder,
    rescanAllFolders,
    cancelScan,
    retryScan,
    refresh,
    exploreSamples,
    leaveSamples,
    dismissError: () => setDismissedError(currentError),
    dismissScan: () => setDismissedScan(scanKey),
    showLastScan: () => setDismissedScan(null),
  };
}

export function useApplication() {
  const context = useContext(ApplicationContext);
  if (!context) throw new Error('RAbbitDen views must be inside the application provider.');
  return context;
}
