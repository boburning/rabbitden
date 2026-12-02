import { IndeterminateProgress } from '@/components/ui/indeterminate-progress';
import { Button } from '@/components/ui/button';
import { FolderPlus } from 'lucide-react';
import type { LibraryRoot, LibrarySnapshot } from '@rabbitden/contracts';
import { EmptyLibrary } from './EmptyLibrary';
import { LibraryInventory } from './LibraryInventory';
import { folderName, plural } from '../lib/format';
import type { LibrarySearch } from '../lib/library-search';

interface Props {
  snapshot: LibrarySnapshot;
  rootIndex: ReadonlyMap<string, LibraryRoot>;
  rootCounts: ReadonlyMap<string, number>;
  search: LibrarySearch;
  onSearchChange: (search: LibrarySearch, replace?: boolean) => void;
  loading: boolean;
  busy: boolean;
  canScan: boolean;
  sample: boolean;
  browser: boolean;
  onAddFolder: () => void;
  onExplore: () => void;
}

export function LibraryView({
  snapshot,
  rootIndex,
  rootCounts,
  search,
  onSearchChange,
  loading,
  busy,
  canScan,
  sample,
  browser,
  onAddFolder,
  onExplore,
}: Props) {
  const root = search.folder ? rootIndex.get(search.folder) : undefined;
  const folderCount = search.folder
    ? (rootCounts.get(search.folder) ?? 0)
    : snapshot.entries.length;
  const collectionLabel = root ? 'in this folder' : `in ${plural(snapshot.roots.length, 'folder')}`;
  const sourceLabel = sample ? 'synthetic examples' : 'stored on this device';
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
          onClick={onAddFolder}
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
          onExplore={onExplore}
          onAddFolder={onAddFolder}
        />
      ) : (
        <LibraryInventory
          entries={snapshot.entries}
          rootIndex={rootIndex}
          search={search}
          onSearchChange={onSearchChange}
          sample={sample}
        />
      )}
    </>
  );
}
