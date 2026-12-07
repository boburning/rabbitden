import { AlertCircle, FolderPlus } from 'lucide-react';

import { Button } from '@/components/ui/button';
import { IndeterminateProgress } from '@/components/ui/indeterminate-progress';

import { useApplication } from '../lib/application-context';
import { errorMessage } from '../lib/errors';
import { folderName, plural } from '../lib/format';
import type { LibrarySearch } from '../lib/library-search';
import { EmptyLibrary } from './EmptyLibrary';
import { LibraryFinishGoals } from './LibraryFinishGoals';
import { LibraryInventory } from './LibraryInventory';
import { ManualLibraryShelves } from './ManualLibraryShelves';
import { SavedLibraryGames } from './SavedLibraryGames';
import { SmartLibraryShelves } from './SmartLibraryShelves';
import { VerifyPreparationReceipt } from './VerifyPreparationReceipt';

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
          <h1 tabIndex={-1}>{root ? folderName(root.path) : 'Your library'}</h1>
          <p>
            {library.data === undefined
              ? loading
                ? 'Opening your local library.'
                : 'Your local library is unavailable.'
              : overview.counts.files > 0
                ? `${plural(folderCount, 'file')} ${collectionLabel} · ${sourceLabel}`
                : 'Add folders to keep a local record of your files.'}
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
      {canScan && client.verifyPreparedCopyReceipt && (
        <VerifyPreparationReceipt verify={client.verifyPreparedCopyReceipt} />
      )}
      {canScan && !search.folder && client.savedRaGoals && client.retroAchievementsProfiles && (
        <LibraryFinishGoals
          clientId={client.id}
          profiles={client.retroAchievementsProfiles}
          service={client.savedRaGoals}
        />
      )}
      {canScan && !search.folder && client.manualShelves && (
        <ManualLibraryShelves
          clientId={client.id}
          service={client.manualShelves}
          revisions={client.shelfChecklistRevisions}
          exportReference={client.exportShelfChecklistReference}
        />
      )}
      {canScan && !search.folder && client.smartShelves && (
        <SmartLibraryShelves clientId={client.id} service={client.smartShelves} />
      )}
      {canScan && !search.folder && client.savedLibraryGames && (
        <SavedLibraryGames clientId={client.id} service={client.savedLibraryGames} />
      )}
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
                <p>Showing the last loaded inventory. {errorMessage(library.error)}</p>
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
