import { useInfiniteQuery, useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useNavigate, useSearch } from '@tanstack/react-router';
import { FolderPlus } from 'lucide-react';
import { useId } from 'react';

import type { useApplication } from '../lib/application-context';
import { errorMessage } from '../lib/errors';
import { formatBytes } from '../lib/format';
import { applicationKeys } from '../lib/library-queries';
import { Button } from './ui/button';
import { IndeterminateProgress } from './ui/indeterminate-progress';
import { NativeSelect, NativeSelectOption } from './ui/native-select';

type Inventory = NonNullable<ReturnType<typeof useApplication>['client']['androidInventory']>;
type Folder = Awaited<ReturnType<Inventory['folders']>>[number];

const filesKey = (clientId: string) => [...applicationKeys.all(clientId), 'android-files'] as const;

export function AndroidLibrary({
  clientId,
  inventory,
}: {
  clientId: string;
  inventory: Inventory;
}) {
  const navigate = useNavigate({ from: '/library' });
  const selected = useSearch({ from: '/library', select: (search) => search.folder });
  const selectId = useId();
  const queryClient = useQueryClient();
  const folderQueryKey = [...applicationKeys.all(clientId), 'android-folders'];
  const folders = useQuery({
    queryKey: folderQueryKey,
    queryFn: inventory.folders,
    networkMode: 'always',
  });
  const folder = folders.data?.find(({ id }) => id === selected) ?? folders.data?.[0];
  const accessKey = [...applicationKeys.all(clientId), 'android-folder-access'];
  const access = useQuery({
    queryKey: [...accessKey, folder?.id],
    queryFn: () => (folder ? inventory.folderAccess(folder.id) : null),
    enabled: Boolean(folder),
    networkMode: 'always',
  });
  const pick = useMutation({
    mutationFn: inventory.pickFolder,
    networkMode: 'always',
    onSuccess: async (id) => {
      if (!id) return;
      await queryClient.resetQueries({ queryKey: filesKey(clientId) });
      await queryClient.invalidateQueries({ queryKey: folderQueryKey });
      await queryClient.invalidateQueries({ queryKey: accessKey });
      await navigate({ search: { folder: id }, state: {} });
    },
    onError: () =>
      Promise.all([
        queryClient.invalidateQueries({ queryKey: folderQueryKey }),
        queryClient.invalidateQueries({ queryKey: accessKey }),
      ]),
  });

  return (
    <>
      <header className="page-heading">
        <div>
          <h1 tabIndex={-1}>Your library</h1>
          <p>Files in folders you added on this device.</p>
        </div>
        <Button
          type="button"
          onClick={() => pick.mutate()}
          disabled={pick.isPending}
          focusableWhenDisabled
        >
          <FolderPlus size={18} />
          Add folder
        </Button>
      </header>
      <div role="status">
        {pick.isPending && <p>Opening the folder…</p>}
        {pick.isSuccess && pick.data && <p>Folder ready.</p>}
      </div>
      {pick.isError && <p role="alert">{errorMessage(pick.error)}</p>}
      {folders.isPending && (
        <div className="loading-library">
          <IndeterminateProgress label="Opening your folders" />
          Opening your folders…
        </div>
      )}
      {folders.isError && (
        <div role="alert">
          <p>{errorMessage(folders.error)}</p>
          <Button type="button" variant="secondary" onClick={() => void folders.refetch()}>
            Reload folders
          </Button>
        </div>
      )}
      {folder && (
        <section aria-label="Folder inventory">
          <div className="android-folder-selection">
            <label htmlFor={selectId}>Folder</label>
            <NativeSelect
              id={selectId}
              value={folder.id}
              onChange={(event) => {
                void navigate({ search: { folder: event.currentTarget.value }, state: {} });
              }}
            >
              {folders.data?.map(({ id, displayName }) => (
                <NativeSelectOption key={id} value={id}>
                  {displayName ?? 'Android folder'}
                </NativeSelectOption>
              ))}
            </NativeSelect>
          </div>
          {(access.data === false || access.isError) && (
            <p className="page-notice">
              Folder access unavailable. Choose the same folder to reconnect it.
            </p>
          )}
          {folder.completedAt ? (
            <AndroidFolderFiles
              key={folder.id}
              clientId={clientId}
              folder={folder}
              inventory={inventory}
            />
          ) : (
            <p>Choose this folder again to read its files.</p>
          )}
        </section>
      )}
      {folders.data?.length === 0 && <p>No folders added.</p>}
    </>
  );
}

function AndroidFolderFiles({
  clientId,
  folder,
  inventory,
}: {
  clientId: string;
  folder: Folder;
  inventory: Inventory;
}) {
  const queryClient = useQueryClient();
  const files = useInfiniteQuery({
    queryKey: [...filesKey(clientId), folder.id],
    queryFn: ({ pageParam }) => inventory.files(folder.id, pageParam),
    networkMode: 'always',
    initialPageParam: null as string | null,
    getNextPageParam: (page) => page.nextCursor ?? undefined,
  });
  const entries = files.data?.pages.flatMap((page) => page.files);
  return (
    <>
      {files.isPending && (
        <div className="loading-library">
          <IndeterminateProgress label="Opening the file list" />
          Opening the file list…
        </div>
      )}
      {files.isError && (
        <div role="alert">
          <p>{errorMessage(files.error)}</p>
          <Button
            type="button"
            variant="secondary"
            onClick={() =>
              void queryClient.resetQueries({ queryKey: [...filesKey(clientId), folder.id] })
            }
          >
            Reload files
          </Button>
        </div>
      )}
      {entries?.length === 0 && <p>No files were found in this folder.</p>}
      {entries && entries.length > 0 && (
        <ul className="folder-activity-list android-file-list" aria-label="Saved files">
          {entries.map((entry) => (
            <li className="folder-activity" key={entry.documentId.join(',')}>
              <span className="android-file-name">{entry.displayName}</span>
              {entry.declaredSize !== null && (
                <span className="android-file-size">{formatBytes(Number(entry.declaredSize))}</span>
              )}
            </li>
          ))}
        </ul>
      )}
      {(files.hasNextPage || (files.data?.pages.length ?? 0) > 1) && (
        <Button
          type="button"
          variant="secondary"
          disabled={files.isFetchingNextPage || files.isError || !files.hasNextPage}
          focusableWhenDisabled
          onClick={() => void files.fetchNextPage()}
        >
          {files.isFetchingNextPage
            ? 'Reading more files…'
            : files.hasNextPage
              ? 'Show more files'
              : 'All files shown'}
        </Button>
      )}
    </>
  );
}
