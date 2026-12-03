import { createContext, useContext, useState } from 'react';
import { useNavigate } from '@tanstack/react-router';
import type { ScanReport } from '@rabbitden/contracts';
import type { ApplicationClient } from './application-client';
import { samplePreviewClient } from './application-client';
import { useApplicationClient } from './client-context';
import { useLibraryData } from './library-queries';
import { errorMessage } from './errors';

interface ApplicationContextValue {
  client: ApplicationClient;
  data: ReturnType<typeof useLibraryData>;
  visibleError: string | null;
  scanReport: ScanReport | null;
  addFolder: () => void;
  scanFolder: (path: string) => void;
  cancelScan: (jobId: string) => void;
  retryScan: (jobId: string) => void;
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
  const initialClient = useApplicationClient();
  const preview = initialClient.environment === 'preview';
  const client = preview && previewSamples ? samplePreviewClient : initialClient;
  const data = useLibraryData(client);
  const { snapshot, busy, busyRoot, canScan } = data;
  const currentError = data.error ? errorMessage(data.error) : null;
  const scanKey = snapshot.lastScan
    ? `${snapshot.lastScan.rootId}:${snapshot.lastScan.completedAt}`
    : null;

  async function refresh() {
    if (busy) return;
    setDismissedError(null);
    setDismissedScan(null);
    await data.reload();
  }

  function resetScanFeedback() {
    data.scan.reset();
    data.retry.reset();
    data.cancel.reset();
    setDismissedError(null);
    setDismissedScan(null);
  }

  function scanFolder(path: string) {
    if (!canScan || busy) return;
    resetScanFeedback();
    data.scan.mutate(path, {
      onSuccess: (report) => {
        // The mutation's onSettled refresh finishes before this navigation callback.
        void navigate({ to: '/library', search: { folder: report.rootId } });
      },
    });
  }

  function addFolder() {
    if (!canScan || busy) return;
    setDismissedError(null);
    data.picker.mutate(undefined, {
      onSuccess: (path) => {
        if (path) scanFolder(path);
      },
    });
  }

  function cancelScan(jobId: string) {
    if (data.activeScan?.id !== jobId || data.activeScan.cancelRequested || data.cancel.isPending)
      return;
    setDismissedError(null);
    data.cancel.mutate(jobId);
  }

  function retryScan(jobId: string) {
    if (!canScan || busy || data.latestScan?.id !== jobId) return;
    resetScanFeedback();
    data.retry.mutate(jobId, {
      onSuccess: (report) => {
        void navigate({ to: '/library', search: { folder: report.rootId } });
      },
    });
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
    scanReport: !busyRoot && scanKey !== dismissedScan ? snapshot.lastScan : null,
    addFolder,
    scanFolder,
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
