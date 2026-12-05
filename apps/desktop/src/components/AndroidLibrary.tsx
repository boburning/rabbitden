import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useLocation, useNavigate, useSearch } from '@tanstack/react-router';
import { FolderPlus } from 'lucide-react';
import { useEffect, useId, useRef, useState } from 'react';

import type { useApplication } from '../lib/application-context';
import { ApplicationError, errorMessage } from '../lib/errors';
import { formatBytes, plural } from '../lib/format';
import { applicationKeys } from '../lib/library-queries';
import { AndroidHashPageImport } from './AndroidHashPageImport';
import { AndroidNesCheck } from './AndroidNesCheck';
import { LibraryPageNavigation } from './LibraryPageNavigation';
import { Button } from './ui/button';
import { IndeterminateProgress } from './ui/indeterminate-progress';
import { NativeSelect } from './ui/native-select';

type Inventory = NonNullable<ReturnType<typeof useApplication>['client']['androidInventory']>;
type Folder = Awaited<ReturnType<Inventory['folders']>>[number];
type FileEntry = Awaited<ReturnType<Inventory['files']>>['files'][number];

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
  // A fresh WebView has no mutation result to select a recovered folder.
  const folder =
    folders.data?.find(({ id }) => id === selected) ??
    folders.data?.reduce<Folder | undefined>((latest, candidate) => {
      if (!latest || (candidate.completedAt ?? '') > (latest.completedAt ?? '')) return candidate;
      return latest;
    }, undefined);
  const accessKey = [...applicationKeys.all(clientId), 'android-folder-access'];
  const access = useQuery({
    queryKey: [...accessKey, folder?.id],
    queryFn: () => (folder ? inventory.folderAccess(folder.id) : null),
    enabled: Boolean(folder),
    networkMode: 'always',
  });
  const refreshAccess = () =>
    Promise.all([
      queryClient.invalidateQueries({ queryKey: folderQueryKey }),
      queryClient.invalidateQueries({ queryKey: accessKey }),
    ]);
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
    onError: refreshAccess,
  });
  const rescan = useMutation({
    mutationFn: (rootId: string) => inventory.rescanFolder(rootId),
    networkMode: 'always',
    onSuccess: async (id) => {
      if (!id) return;
      await refreshAccess();
      await queryClient.resetQueries({ queryKey: [...filesKey(clientId), id] });
    },
    onError: refreshAccess,
  });
  const busy = pick.isPending || rescan.isPending;
  const selectedRescan = rescan.variables === folder?.id;

  return (
    <>
      <header className="page-heading">
        <div>
          <h1 tabIndex={-1}>Your library</h1>
          <p>Files in folders you added on this device.</p>
        </div>
        <Button
          type="button"
          onClick={() => {
            rescan.reset();
            pick.mutate();
          }}
          disabled={busy}
          focusableWhenDisabled
        >
          <FolderPlus size={18} />
          Add folder
        </Button>
      </header>
      <div role="status">
        {pick.isPending && <p>Opening the folder…</p>}
        {pick.isSuccess && pick.data && <p>Folder ready.</p>}
        {selectedRescan && rescan.isPending && <p>Scanning the folder…</p>}
        {rescan.isSuccess && rescan.data === folder?.id && <p>Folder rescanned.</p>}
      </div>
      {pick.isError && <p role="alert">{errorMessage(pick.error)}</p>}
      {selectedRescan && rescan.isError && <p role="alert">{errorMessage(rescan.error)}</p>}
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
                <option key={id} value={id}>
                  {displayName ?? 'Android folder'}
                </option>
              ))}
            </NativeSelect>
            {access.data === true && (
              <Button
                type="button"
                variant="secondary"
                disabled={busy}
                focusableWhenDisabled
                onClick={() => {
                  pick.reset();
                  rescan.mutate(folder.id);
                }}
              >
                Rescan folder
              </Button>
            )}
          </div>
          {(access.data === false || access.isError) && (
            <p className="page-notice">
              Folder access unavailable. Choose the same folder to reconnect it.
            </p>
          )}
          {folder.completedAt ? (
            <AndroidFolderFiles
              key={JSON.stringify([clientId, folder.id])}
              clientId={clientId}
              folder={folder}
              inventory={inventory}
              available={access.data === true}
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
  available,
}: {
  clientId: string;
  folder: Folder;
  inventory: Inventory;
  available: boolean;
}) {
  const queryClient = useQueryClient();
  const navigate = useNavigate({ from: '/library' });
  const cursor = useSearch({ from: '/library', select: (search) => search.cursor ?? null });
  const history = useLocation({ select: (location) => location.state.libraryPages });
  const [pageNotice, setPageNotice] = useState<string | null>(null);
  const [selection, setSelection] = useState<{
    file: FileEntry;
    action: 'check' | 'import';
    completedAt: string | null;
  } | null>(null);
  const selected = selection?.completedAt === folder.completedAt ? selection : null;
  const actionId = useId();
  const selectedTrigger = useRef<HTMLButtonElement>(null);
  const resultsCount = useRef<HTMLSpanElement>(null);
  const pageKey = [...filesKey(clientId), folder.id, folder.completedAt, cursor] as const;
  const pageScope = JSON.stringify([clientId, 'android-files', folder.id, folder.completedAt]);
  const previous =
    history?.scope === pageScope && history.cursor === cursor ? history.previous : [];
  const files = useQuery({
    queryKey: pageKey,
    queryFn: () => inventory.files(folder.id, cursor),
    // Match desktop paging: retain cursor history, not every visited file page.
    gcTime: 0,
    networkMode: 'always',
    retry: false,
  });
  const changed = files.error instanceof ApplicationError && files.error.code === 'library_changed';
  const invalidCursor =
    !!cursor &&
    files.error instanceof ApplicationError &&
    (changed || files.error.code === 'invalid_library_page');
  useEffect(() => {
    if (!invalidCursor) return;
    setPageNotice(
      changed
        ? 'The library changed. Returned to the first page of the current inventory.'
        : 'That page is no longer available. Returned to the first page.',
    );
    void navigate({ search: { folder: folder.id }, state: {}, replace: true });
    if (changed)
      void queryClient.invalidateQueries({
        queryKey: [...applicationKeys.all(clientId), 'android-folders'],
      });
  }, [changed, clientId, folder.id, invalidCursor, navigate, queryClient]);

  function changePage(nextCursor: string | null, prior: readonly (string | null)[]) {
    setPageNotice(null);
    setSelection(null);
    void navigate({
      search: { folder: folder.id, ...(nextCursor ? { cursor: nextCursor } : {}) },
      state: nextCursor
        ? { libraryPages: { scope: pageScope, cursor: nextCursor, previous: prior } }
        : {},
    });
  }

  const entries = invalidCursor ? undefined : files.data?.files;
  const next = files.data?.nextCursor;
  const showPagination = files.isPending || !!cursor || !!next;
  const pageLabel = cursor && previous[0] !== null ? 'this page' : `page ${previous.length + 1}`;
  function closeAction() {
    setSelection(null);
    const trigger = selectedTrigger.current;
    (trigger?.isConnected ? trigger : resultsCount.current)?.focus();
  }

  async function refreshAfterImport() {
    const queryKeys = [filesKey(clientId), applicationKeys.raChecks(clientId)];
    await Promise.all(queryKeys.map((queryKey) => queryClient.cancelQueries({ queryKey })));
    await Promise.all(queryKeys.map((queryKey) => queryClient.invalidateQueries({ queryKey })));
  }
  return (
    <>
      <div className="library-page-controls has-pages">
        <span className="results-count" role="status" ref={resultsCount} tabIndex={-1}>
          {entries &&
            (showPagination
              ? `${plural(entries.length, 'file')} on ${pageLabel}`
              : plural(entries.length, 'file'))}
        </span>
        {showPagination && (
          <LibraryPageNavigation
            prev={
              !files.isFetching && previous.length > 0
                ? () => changePage(previous.at(-1) ?? null, previous.slice(0, -1))
                : undefined
            }
            next={
              !files.isFetching && !files.isError && next
                ? () => changePage(next, [...previous, cursor])
                : undefined
            }
            first={
              !files.isFetching && cursor && previous[0] !== null
                ? () => changePage(null, [])
                : undefined
            }
          />
        )}
      </div>
      {pageNotice && (
        <p className="page-notice" role="status">
          {pageNotice}
        </p>
      )}
      {(files.isPending || invalidCursor) && (
        <div className="loading-library">
          <IndeterminateProgress label="Opening the file list" />
          Opening the file list…
        </div>
      )}
      {files.isError && !invalidCursor && (
        <div role="alert">
          <p>{errorMessage(files.error)}</p>
          <Button
            type="button"
            variant="secondary"
            disabled={files.isFetching}
            focusableWhenDisabled
            onClick={(event) => {
              if (document.activeElement === event.currentTarget)
                event.currentTarget.closest('main')?.focus();
              void files.refetch();
            }}
          >
            Retry page
          </Button>
        </div>
      )}
      {selected?.action === 'check' && (
        <AndroidNesCheck
          key={selected.file.documentId.join(',')}
          id={actionId}
          clientId={clientId}
          rootId={folder.id}
          documentId={selected.file.documentId}
          fileName={selected.file.displayName}
          inventory={inventory}
          available={available}
          onChecked={() => queryClient.invalidateQueries({ queryKey: filesKey(clientId) })}
          onClose={closeAction}
        />
      )}
      {selected?.action === 'import' && (
        <AndroidHashPageImport
          key={selected.file.documentId.join(',')}
          id={actionId}
          clientId={clientId}
          rootId={folder.id}
          documentId={selected.file.documentId}
          fileName={selected.file.displayName}
          inventory={inventory}
          available={available}
          onImported={refreshAfterImport}
          onClose={closeAction}
        />
      )}
      {entries?.length === 0 && <p>No files were found in this folder.</p>}
      {entries && entries.length > 0 && (
        <ul className="folder-activity-list android-file-list" aria-label="Saved files">
          {entries.map((entry) => {
            const key = entry.documentId.join(',');
            const action = /\.nes$/i.test(entry.displayName)
              ? 'check'
              : /[^/]+\.html?$/i.test(entry.displayName)
                ? 'import'
                : null;
            const active =
              action === selected?.action && selected?.file.documentId.join(',') === key;
            return (
              <li key={key}>
                <div className="folder-activity">
                  <span className="android-file-name">{entry.displayName}</span>
                  {entry.declaredSize !== null && (
                    <span className="android-file-size">
                      {formatBytes(Number(entry.declaredSize))}
                    </span>
                  )}
                  {action && (
                    <Button
                      type="button"
                      size="sm"
                      variant="secondary"
                      aria-label={`${action === 'check' ? 'File check' : 'Import hashes'} for ${entry.displayName}`}
                      aria-expanded={active}
                      aria-controls={active ? actionId : undefined}
                      onClick={(event) => {
                        selectedTrigger.current = event.currentTarget;
                        setSelection(
                          active ? null : { file: entry, action, completedAt: folder.completedAt },
                        );
                      }}
                    >
                      {action === 'check' ? 'File check' : 'Import hashes'}
                    </Button>
                  )}
                </div>
              </li>
            );
          })}
        </ul>
      )}
    </>
  );
}
