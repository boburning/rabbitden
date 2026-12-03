import { IndeterminateProgress } from '@/components/ui/indeterminate-progress';
import { Button } from '@/components/ui/button';
import { AlertCircle, FolderPlus } from 'lucide-react';
import { EmptyLibrary } from './EmptyLibrary';
import { LibraryInventory } from './LibraryInventory';
import { useApplication } from '../lib/application-context';
import { folderName, plural } from '../lib/format';
import { errorMessage } from '../lib/errors';
import type { LibrarySearch } from '../lib/library-search';

interface Props {
  search: LibrarySearch;
  onSearchChange: (search: LibrarySearch, replace?: boolean) => void;
}

export function LibraryView({ search, onSearchChange }: Props) {
  const { client, data, addFolder, exploreSamples } = useApplication();
  const { library, overview, rootIndex, loading, busy, canScan, reloadRead } = data;
  const browser = client.environment === 'preview';
  const root = search.folder ? rootIndex.get(search.folder) : undefined;
  const folderCount = search.folder
    ? (overview.roots.find(({ root }) => root.id === search.folder)?.counts.files ?? 0)
    : overview.counts.files;
  const collectionLabel = root ? 'in this folder' : `in ${plural(overview.roots.length, 'folder')}`;
  const sourceLabel = client.samples ? 'synthetic examples' : 'stored on this device';
  return (
    <>
      <header className="page-heading">
        <div>
          <h1>{root ? folderName(root.path) : 'Your library'}</h1>
          <p>
            {library.data === undefined
              ? loading
                ? 'Opening your local library.'
                : 'Your library is unavailable until it can be read.'
              : overview.counts.files > 0
                ? `${plural(folderCount, 'file')} ${collectionLabel} · ${sourceLabel}`
                : 'Bring your collection home.'}
          </p>
        </div>
        <Button
          variant="default"
          type="button"
          onClick={addFolder}
          disabled={!canScan || busy || loading}
          title={browser ? 'Folder scanning is available in the desktop application.' : undefined}
        >
          <FolderPlus size={18} />
          Add folder
        </Button>
      </header>
      {library.isError && library.data === undefined ? (
        <section className="no-results library-read-failure" role="alert">
          <AlertCircle size={32} />
          <h2>Couldn’t load your library</h2>
          <p>{errorMessage(library.error)}</p>
          <Button
            type="button"
            onClick={() => void reloadRead()}
            disabled={busy || library.isFetching}
          >
            {library.isFetching ? 'Reloading library…' : 'Reload library'}
          </Button>
        </section>
      ) : loading ? (
        <div className="loading-library" role="status">
          <IndeterminateProgress label="Opening your local library" />
          Opening your local library…
        </div>
      ) : (
        <>
          {library.isError && (
            <div className="message warning-message library-read-warning" role="alert">
              <AlertCircle size={20} />
              <div>
                <strong>Couldn’t refresh your library</strong>
                <p>Showing the last successful read. {errorMessage(library.error)}</p>
              </div>
              <Button
                variant="secondary"
                type="button"
                onClick={() => void reloadRead()}
                disabled={busy || library.isFetching}
              >
                Reload library
              </Button>
            </div>
          )}
          {overview.counts.files === 0 ? (
            <EmptyLibrary
              hasFolders={overview.roots.length > 0}
              browser={browser}
              canScan={canScan}
              busy={busy}
              onExplore={exploreSamples}
              onAddFolder={addFolder}
            />
          ) : (
            <LibraryInventory
              revision={overview.revision}
              rootIndex={rootIndex}
              search={search}
              onSearchChange={onSearchChange}
              sample={client.samples}
            />
          )}
        </>
      )}
    </>
  );
}
