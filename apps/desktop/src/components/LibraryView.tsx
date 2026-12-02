import { IndeterminateProgress } from '@/components/ui/indeterminate-progress';
import { Button } from '@/components/ui/button';
import { FolderPlus } from 'lucide-react';
import { EmptyLibrary } from './EmptyLibrary';
import { LibraryInventory } from './LibraryInventory';
import { useApplication } from '../lib/application-context';
import { folderName, plural } from '../lib/format';
import type { LibrarySearch } from '../lib/library-search';

interface Props {
  search: LibrarySearch;
  onSearchChange: (search: LibrarySearch, replace?: boolean) => void;
}

export function LibraryView({ search, onSearchChange }: Props) {
  const { client, data, addFolder, exploreSamples } = useApplication();
  const { snapshot, indexes, loading, busy, canScan } = data;
  const browser = client.environment === 'preview';
  const root = search.folder ? indexes.roots.get(search.folder) : undefined;
  const folderCount = search.folder
    ? (indexes.rootCounts.get(search.folder) ?? 0)
    : snapshot.entries.length;
  const collectionLabel = root ? 'in this folder' : `in ${plural(snapshot.roots.length, 'folder')}`;
  const sourceLabel = client.samples ? 'synthetic examples' : 'stored on this device';
  return (
    <>
      <header className="page-heading">
        <div>
          <h1>{root ? folderName(root.path) : 'Your library'}</h1>
          <p>
            {snapshot.entries.length > 0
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
      {loading ? (
        <div className="loading-library" role="status">
          <IndeterminateProgress label="Opening your local library" />
          Opening your local library…
        </div>
      ) : snapshot.entries.length === 0 ? (
        <EmptyLibrary
          hasFolders={snapshot.roots.length > 0}
          browser={browser}
          canScan={canScan}
          busy={busy}
          onExplore={exploreSamples}
          onAddFolder={addFolder}
        />
      ) : (
        <LibraryInventory
          entries={snapshot.entries}
          rootIndex={indexes.roots}
          search={search}
          onSearchChange={onSearchChange}
          sample={client.samples}
        />
      )}
    </>
  );
}
