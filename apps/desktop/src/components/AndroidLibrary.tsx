import { useIsMutating, useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useLocation, useNavigate, useRouter, useSearch } from '@tanstack/react-router';
import { FolderPlus } from 'lucide-react';
import { useEffect, useId, useRef, useState } from 'react';

import type { useApplication } from '../lib/application-context';
import { ApplicationError, errorMessage } from '../lib/errors';
import { formatBytes, plural } from '../lib/format';
import { applicationKeys } from '../lib/library-queries';
import { AndroidHashPageImport } from './AndroidHashPageImport';
import { AndroidNesCheck } from './AndroidNesCheck';
import { AndroidPspHomebrewCheck } from './AndroidPspHomebrewCheck';
import { LibraryPageNavigation } from './LibraryPageNavigation';
import { Button } from './ui/button';
import { IndeterminateProgress } from './ui/indeterminate-progress';
import { NativeSelect } from './ui/native-select';

type Inventory = NonNullable<ReturnType<typeof useApplication>['client']['androidInventory']>;
type Folder = Awaited<ReturnType<Inventory['folders']>>[number];
type FileEntry = Awaited<ReturnType<Inventory['files']>>['files'][number];
const fileActions = { check: 'File check', psp: 'PSP package check', import: 'Import hashes' };

const filesKey = (clientId: string) => [...applicationKeys.all(clientId), 'android-files'] as const;

export function AndroidLibrary({
  clientId,
  inventory,
}: {
  clientId: string;
  inventory: Inventory;
}) {
  const navigate = useNavigate({ from: '/library' });
  const router = useRouter();
  const selected = useSearch({ from: '/library', select: (search) => search.folder });
  const selectId = useId();
  const folderSelect = useRef<HTMLSelectElement>(null);
  const queryClient = useQueryClient();
  const folderQueryKey = [...applicationKeys.all(clientId), 'android-folders'];
  const mutationKey = [...folderQueryKey, 'operation'];
  const busy = useIsMutating({ mutationKey, exact: true }) > 0;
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
  const folderAccessKey = [...accessKey, folder?.id];
  const access = useQuery({
    queryKey: folderAccessKey,
    queryFn: () => (folder ? inventory.folderAccess(folder.id) : null),
    enabled: Boolean(folder),
    networkMode: 'always',
    retry: false,
  });
  // A check started on activity return still owns the native worker.
  const recheckAccess = () =>
    queryClient.invalidateQueries({ queryKey: accessKey }, { cancelRefetch: false });
  const recheckGrantedFolder = async (id: string) => {
    // An earlier provider read may have sampled access before the picker saved the grant.
    const pendingChecks = queryClient.getQueryCache().findAll({
      queryKey: accessKey,
      fetchStatus: 'fetching',
    });
    await Promise.allSettled(
      pendingChecks.map((query) => query.promise).filter((pending) => pending !== undefined),
    );
    await queryClient.invalidateQueries(
      { queryKey: [...accessKey, id], exact: true },
      { cancelRefetch: false },
    );
  };
  const refreshAccess = () =>
    Promise.all([queryClient.invalidateQueries({ queryKey: folderQueryKey }), recheckAccess()]);
  const pick = useMutation({
    mutationKey,
    mutationFn: inventory.pickFolder,
    networkMode: 'always',
    onSuccess: async (id) => {
      if (!id) return;
      await recheckGrantedFolder(id);
      await queryClient.resetQueries({ queryKey: filesKey(clientId) });
      await queryClient.invalidateQueries({ queryKey: folderQueryKey });
      await navigate({ search: { folder: id }, state: {} });
    },
    onError: refreshAccess,
  });
  const scan = useMutation({
    mutationKey,
    mutationFn: ({ rootId, reconnect }: { rootId: string; reconnect: boolean }) =>
      reconnect ? inventory.reconnectFolder(rootId) : inventory.rescanFolder(rootId),
    networkMode: 'always',
    onSuccess: async (id, { reconnect }) => {
      if (!id) return;
      if (reconnect) {
        await recheckGrantedFolder(id);
        await queryClient.invalidateQueries({ queryKey: folderQueryKey });
      } else {
        await refreshAccess();
      }
      const location = router.state.location;
      if (
        reconnect &&
        location.pathname === '/library' &&
        (location.search.folder === undefined || location.search.folder === id)
      ) {
        await navigate({ search: { folder: id }, replace: true, state: {} });
      }
      await queryClient.resetQueries({ queryKey: [...filesKey(clientId), id] });
    },
    onError: refreshAccess,
  });
  const accessUnavailable = access.isSuccess && access.data === false;
  const accessAvailable = access.isSuccess && access.data === true;
  const checkingAccess = access.isFetching;
  const accessFailed = access.isError && !checkingAccess;
  const selectedScan = scan.variables?.rootId === folder?.id;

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
            if (queryClient.isMutating({ mutationKey, exact: true })) return;
            scan.reset();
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
        {selectedScan && scan.isPending && (
          <p>{scan.variables?.reconnect ? 'Opening the folder…' : 'Scanning the folder…'}</p>
        )}
        {scan.isSuccess && scan.data === folder?.id && (
          <p>{scan.variables?.reconnect ? 'Folder reconnected.' : 'Folder rescanned.'}</p>
        )}
      </div>
      {pick.isError && <p role="alert">{errorMessage(pick.error)}</p>}
      {selectedScan && scan.isError && <p role="alert">{errorMessage(scan.error)}</p>}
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
              ref={folderSelect}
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
            {(accessAvailable || accessUnavailable) && (
              <Button
                type="button"
                variant="secondary"
                disabled={busy || checkingAccess}
                focusableWhenDisabled
                onClick={() => {
                  if (
                    queryClient.isMutating({ mutationKey, exact: true }) ||
                    queryClient.isFetching({ queryKey: folderAccessKey, exact: true })
                  )
                    return;
                  pick.reset();
                  scan.mutate({ rootId: folder.id, reconnect: accessUnavailable });
                }}
              >
                {accessUnavailable ? 'Reconnect folder' : 'Rescan folder'}
              </Button>
            )}
            {accessFailed && (
              <Button
                type="button"
                variant="secondary"
                disabled={busy}
                focusableWhenDisabled
                onClick={(event) => {
                  if (document.activeElement === event.currentTarget) folderSelect.current?.focus();
                  void access.refetch({ cancelRefetch: false });
                }}
              >
                Retry access check
              </Button>
            )}
          </div>
          {checkingAccess && <p className="page-notice">Checking folder access…</p>}
          <div role="status">
            {accessFailed && <p className="page-notice">{errorMessage(access.error)}</p>}
            {accessUnavailable && !checkingAccess && (
              <p className="page-notice">
                Folder access unavailable. Reconnect this folder to read its current files.
              </p>
            )}
          </div>
          {folder.completedAt ? (
            <AndroidFolderFiles
              key={JSON.stringify([clientId, folder.id])}
              clientId={clientId}
              folder={folder}
              inventory={inventory}
              available={accessAvailable && !checkingAccess}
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
    action: keyof typeof fileActions;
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
      {selected?.action === 'psp' && (
        <AndroidPspHomebrewCheck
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
      {entries?.length === 0 && <p>No files were found in this folder.</p>}
      {entries && entries.length > 0 && (
        <ul className="folder-activity-list android-file-list" aria-label="Saved files">
          {entries.map((entry) => {
            const key = entry.documentId.join(',');
            const action = /\.nes$/i.test(entry.displayName)
              ? 'check'
              : /\.pbp$/i.test(entry.displayName)
                ? 'psp'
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
                      className={action === 'psp' ? 'android-psp-check-trigger' : ''}
                      aria-label={`${fileActions[action]} for ${entry.displayName}`}
                      aria-expanded={active}
                      aria-controls={active ? actionId : undefined}
                      onClick={(event) => {
                        selectedTrigger.current = event.currentTarget;
                        setSelection(
                          active ? null : { file: entry, action, completedAt: folder.completedAt },
                        );
                      }}
                    >
                      {fileActions[action]}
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
