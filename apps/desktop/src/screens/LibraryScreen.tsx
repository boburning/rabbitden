import { useNavigate, useSearch } from '@tanstack/react-router';
import { AlertCircle, Folder, RefreshCw } from 'lucide-react';

import { Button } from '@/components/ui/button';

import { AndroidLibrary } from '../components/AndroidLibrary';
import { LibraryView } from '../components/LibraryView';
import { useApplication } from '../lib/application-context';
import { ApplicationError, errorMessage } from '../lib/errors';
import { displayPath, folderName, formatDate, plural } from '../lib/format';
import { useFolderWatch } from '../lib/library-queries';
import { manualShelfPaginationState, type LibrarySearch } from '../lib/library-search';

export function LibraryScreen() {
  const { client, data } = useApplication();
  return data.androidLibrary && client.androidInventory ? (
    <AndroidLibrary clientId={client.id} inventory={client.androidInventory} />
  ) : (
    <DesktopLibrary />
  );
}

function DesktopLibrary() {
  const { client, data, refreshRoot, locateFolder, rescanAllFolders, refresh, showLastScan } =
    useApplication();
  const search = useSearch({ from: '/library' });
  const navigate = useNavigate({ from: '/library' });
  const { overview, loading, refreshing, busy, canScan } = data;
  const native = client.environment !== 'preview';
  const { status: watchStatus, change: changeWatch } = useFolderWatch(client);
  const watch = watchStatus.data;
  const activeWatch = watch?.state === 'watching' || watch?.state === 'stopping' ? watch : null;
  const reconciliation = data.reconcile.data;
  const reconciliationCancelled =
    data.reconcile.error instanceof ApplicationError &&
    data.reconcile.error.code === 'scan_cancelled' &&
    data.reconcile.error.recordingCode === null;

  function updateSearch(next: LibrarySearch, replace = false) {
    void navigate({
      search: next,
      replace,
      state: (current) => ({
        ...(next.savedAfter && current.savedLibraryPages
          ? { savedLibraryPages: current.savedLibraryPages }
          : {}),
        ...(next.manualShelf ? manualShelfPaginationState(current) : {}),
      }),
    });
  }

  return (
    <>
      <LibraryView key={client.id} search={search} onSearchChange={updateSearch} />
      {overview.roots.length > 0 && (
        <section className="folder-management" aria-label="Folder scans">
          <div className="section-heading">
            <h2>Folder activity</h2>
            {native && (
              <div className="activity-actions">
                {canScan && client.reconcileFolders && (
                  <Button
                    variant="secondary"
                    type="button"
                    onClick={rescanAllFolders}
                    disabled={busy || loading}
                    focusableWhenDisabled
                  >
                    Rescan all folders
                  </Button>
                )}
                {overview.lastScan && (
                  <Button
                    variant="link"
                    className={overview.lastScan.complete ? '' : 'incomplete-scan-link'}
                    type="button"
                    onClick={showLastScan}
                  >
                    {!overview.lastScan.complete && <AlertCircle size={15} />}
                    {overview.lastScan.complete
                      ? 'Last scan details'
                      : 'Latest scan incomplete · View details'}
                  </Button>
                )}
                <Button
                  variant="link"
                  type="button"
                  onClick={() => void refresh()}
                  disabled={busy || refreshing}
                >
                  <RefreshCw size={15} />
                  Refresh library
                </Button>
              </div>
            )}
          </div>
          {client.reconcileFolders && (
            <div role="status">
              {data.reconcile.isPending && <p>Scanning registered folders…</p>}
              {reconciliationCancelled && (
                <p>Scan canceled. Finished folders kept their results.</p>
              )}
              {reconciliation && (
                <p>
                  {plural(reconciliation.completedRoots, 'folder')} scanned completely.
                  {reconciliation.partialRoots > 0 &&
                    ` ${plural(reconciliation.partialRoots, 'folder')} incomplete.`}
                  {reconciliation.failedRoots > 0 &&
                    ` ${plural(reconciliation.failedRoots, 'folder')} failed.`}
                </p>
              )}
              {reconciliation?.firstProblem?.kind === 'failed' && (
                <p>{reconciliation.firstProblem.message}</p>
              )}
            </div>
          )}
          {client.folderWatch && (changeWatch.error || watchStatus.error) && (
            <p role="alert">{errorMessage(changeWatch.error ?? watchStatus.error)}</p>
          )}
          <div className="folder-activity-list">
            {overview.roots.map(({ root }) => {
              const watched = activeWatch?.rootId === root.id ? activeWatch : null;
              return (
                <div
                  className="folder-activity"
                  key={root.id}
                  role="group"
                  aria-label={displayPath(root.path)}
                >
                  <Folder size={18} />
                  <div>
                    <strong>{folderName(root.path)}</strong>
                    <span className="folder-path">{displayPath(root.path)}</span>
                    {client.folderWatch && (
                      <span className="folder-watch-status" role="status">
                        {watched?.state === 'watching' &&
                          (watched.notifications
                            ? 'Automatic refresh is on.'
                            : 'Refreshing periodically while the app is open.')}
                        {watched?.state === 'stopping' && 'Stopping after the current scan.'}
                        {watch?.state === 'stopped' &&
                          watch.rootId === root.id &&
                          'Automatic refresh stopped. ' + watch.message}
                      </span>
                    )}
                  </div>
                  <span className="last-scan-label">
                    {client.samples ? 'Example scan' : 'Last scan'}
                    <strong>{formatDate(root.lastScannedAt)}</strong>
                  </span>
                  <span className="folder-actions">
                    {canScan && client.folderWatch && (
                      <Button
                        variant="link"
                        size="sm"
                        type="button"
                        onClick={() =>
                          changeWatch.mutate({ rootId: root.id, stop: Boolean(watched) })
                        }
                        disabled={
                          !watch ||
                          changeWatch.isPending ||
                          watched?.state === 'stopping' ||
                          (activeWatch !== null && !watched)
                        }
                        focusableWhenDisabled
                        title={
                          activeWatch && !watched
                            ? 'Stop automatic refresh for the other folder first.'
                            : undefined
                        }
                      >
                        {watched ? 'Stop automatic refresh' : 'Refresh automatically'}
                      </Button>
                    )}
                    {canScan && client.rebindRoot && (
                      <Button
                        variant="link"
                        size="sm"
                        type="button"
                        onClick={() => locateFolder(root)}
                        disabled={busy || loading}
                        focusableWhenDisabled
                      >
                        Locate folder
                      </Button>
                    )}
                    <Button
                      variant="secondary"
                      size="sm"
                      type="button"
                      onClick={() => refreshRoot(root)}
                      disabled={!canScan || busy || loading}
                      focusableWhenDisabled={canScan}
                      title={
                        client.samples
                          ? 'Rescanning requires a real folder in the desktop app.'
                          : undefined
                      }
                    >
                      <RefreshCw size={15} />
                      Rescan
                    </Button>
                  </span>
                </div>
              );
            })}
          </div>
        </section>
      )}
    </>
  );
}
