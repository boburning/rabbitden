import { Button } from '@/components/ui/button';
import { useNavigate, useSearch } from '@tanstack/react-router';
import { AlertCircle, Folder, RefreshCw } from 'lucide-react';
import { LibraryView } from '../components/LibraryView';
import { useApplication } from '../lib/application-context';
import { folderName, formatDate } from '../lib/format';
import type { LibrarySearch } from '../lib/library-search';

export function LibraryScreen() {
  const { client, data, addFolder, scanFolder, refresh, exploreSamples, showLastScan } =
    useApplication();
  const search = useSearch({ from: '/library' });
  const navigate = useNavigate({ from: '/library' });
  const { snapshot, indexes, loading, busy, canScan } = data;
  const native = client.environment !== 'preview';

  function updateSearch(next: LibrarySearch, replace = false) {
    void navigate({ search: next, replace });
  }

  return (
    <>
      <LibraryView
        key={client.id}
        snapshot={snapshot}
        rootIndex={indexes.roots}
        rootCounts={indexes.rootCounts}
        search={search}
        onSearchChange={updateSearch}
        loading={loading}
        busy={busy}
        canScan={canScan}
        sample={client.samples}
        browser={!native}
        onAddFolder={() => void addFolder()}
        onExplore={exploreSamples}
      />
      {snapshot.roots.length > 0 && (
        <section className="folder-management" aria-label="Folder scans">
          <div className="section-heading">
            <h2>Folder activity</h2>
            {native && (
              <div className="activity-actions">
                {snapshot.lastScan && (
                  <Button
                    variant="link"
                    className={snapshot.lastScan.complete ? '' : 'incomplete-scan-link'}
                    type="button"
                    onClick={showLastScan}
                  >
                    {!snapshot.lastScan.complete && <AlertCircle size={15} />}
                    {snapshot.lastScan.complete
                      ? 'Last scan details'
                      : 'Latest scan incomplete · View details'}
                  </Button>
                )}
                <Button
                  variant="link"
                  type="button"
                  onClick={() => void refresh()}
                  disabled={busy || loading}
                >
                  <RefreshCw size={15} />
                  Refresh library
                </Button>
              </div>
            )}
          </div>
          <div className="folder-activity-list">
            {snapshot.roots.map((root) => (
              <div className="folder-activity" key={root.id}>
                <Folder size={18} />
                <div>
                  <strong>{folderName(root.path)}</strong>
                  <span className="folder-path">{root.path}</span>
                </div>
                <span className="last-scan-label">
                  {client.samples ? 'Example scan' : 'Last scan'}
                  <strong>{formatDate(root.lastScannedAt)}</strong>
                </span>
                <Button
                  variant="secondary"
                  size="sm"
                  type="button"
                  onClick={() => void scanFolder(root.path)}
                  disabled={!canScan || busy || loading}
                  title={
                    client.samples
                      ? 'Rescanning requires a real folder in the desktop app.'
                      : undefined
                  }
                >
                  <RefreshCw size={15} />
                  Rescan
                </Button>
              </div>
            ))}
          </div>
        </section>
      )}
    </>
  );
}
