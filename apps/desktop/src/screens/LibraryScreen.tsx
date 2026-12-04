import { useNavigate, useSearch } from '@tanstack/react-router';
import { AlertCircle, Folder, RefreshCw } from 'lucide-react';

import { Button } from '@/components/ui/button';

import { AndroidLibrary } from '../components/AndroidLibrary';
import { LibraryView } from '../components/LibraryView';
import { useApplication } from '../lib/application-context';
import { folderName, formatDate } from '../lib/format';
import type { LibrarySearch } from '../lib/library-search';

export function LibraryScreen() {
  const { client, data } = useApplication();
  return data.androidLibrary && client.androidInventory ? (
    <AndroidLibrary clientId={client.id} inventory={client.androidInventory} />
  ) : (
    <DesktopLibrary />
  );
}

function DesktopLibrary() {
  const { client, data, refreshRoot, refresh, showLastScan } = useApplication();
  const search = useSearch({ from: '/library' });
  const navigate = useNavigate({ from: '/library' });
  const { overview, loading, refreshing, busy, canScan } = data;
  const native = client.environment !== 'preview';

  function updateSearch(next: LibrarySearch, replace = false) {
    void navigate({ search: next, replace, state: {} });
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
          <div className="folder-activity-list">
            {overview.roots.map(({ root }) => (
              <div className="folder-activity" key={root.id} role="group" aria-label={root.path}>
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
              </div>
            ))}
          </div>
        </section>
      )}
    </>
  );
}
