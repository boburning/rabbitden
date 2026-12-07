import type { LibraryEntry, LibraryRoot } from '@rabbitden/contracts';
import { skipToken, useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useLocation, useNavigate } from '@tanstack/react-router';
import { AlertCircle, Info, Search, ShieldCheck, X } from 'lucide-react';
import { useEffect, useId, useLayoutEffect, useRef, useState } from 'react';

import { Button } from '@/components/ui/button';

import { useApplication } from '../lib/application-context';
import { ApplicationError, errorMessage } from '../lib/errors';
import { plural } from '../lib/format';
import {
  applicationKeys,
  libraryPageQueryOptions,
  libraryScanKey,
  usePreparedOpenOverview,
  type SavedSnapshot,
} from '../lib/library-queries';
import {
  libraryPageRequest,
  shelfPaginationState,
  validateLibrarySearch,
} from '../lib/library-search';
import type { LibrarySearch, LibrarySelectedCopy } from '../lib/library-search';
import { FileDetails } from './FileDetails';
import { FileTable } from './FileTable';
import { LibraryPageNavigation } from './LibraryPageNavigation';
import { LibrarySaveHistory } from './LibrarySaveHistory';
import { IndeterminateProgress } from './ui/indeterminate-progress';
import { Input } from './ui/input';
import { NativeSelect } from './ui/native-select';

const SEARCH_DELAY_MS = 180;

interface Props {
  rootIndex: ReadonlyMap<string, LibraryRoot>;
  search: LibrarySearch;
  onSearchChange: (search: LibrarySearch, replace?: boolean) => void;
  sample: boolean;
}

type InventoryResultsMount = {
  view: string;
  scan: string;
  mountedScan: string;
  retainedOpen: symbol | undefined;
};
type SaveReviewRequest = { snapshot: SavedSnapshot; control?: HTMLButtonElement };

function PageReadFailure({
  error,
  retained,
  retry,
}: {
  error: Error;
  retained: boolean;
  retry: () => void;
}) {
  const button = useRef<HTMLButtonElement>(null);
  function focusResults(control: HTMLButtonElement | null) {
    if (control && document.activeElement === control)
      control.closest<HTMLElement>('.file-list-region')?.focus();
  }
  useLayoutEffect(() => {
    const control = button.current;
    return () => focusResults(control);
  }, []);
  return (
    <div className="message warning-message library-read-warning" role="alert">
      <AlertCircle size={20} aria-hidden="true" />
      <div>
        <strong>{retained ? 'Couldn’t refresh these files' : 'Couldn’t load these files'}</strong>
        <p>
          {retained ? 'Showing the last loaded files. ' : ''}
          {errorMessage(error)}
        </p>
      </div>
      <Button
        ref={button}
        type="button"
        variant="secondary"
        onClick={() => {
          focusResults(button.current);
          retry();
        }}
      >
        Retry page
      </Button>
    </div>
  );
}

export function LibraryInventory({ rootIndex, search, onSearchChange, sample }: Props) {
  const { client, data } = useApplication();
  const { library, overview } = data;
  const { isFetching: overviewFetching, refetch: refetchOverview } = library;
  const queryClient = useQueryClient();
  const navigate = useNavigate({ from: '/library' });
  const history = useLocation({ select: (location) => location.state.libraryPages });
  const historyCopy = useLocation({ select: (location) => location.state.librarySelectedCopy });
  const [returnCopy, setReturnCopy] = useState(historyCopy);
  if (
    returnCopy &&
    (historyCopy?.id !== returnCopy.id ||
      historyCopy.sha256 !== returnCopy.sha256 ||
      historyCopy.snapshotId !== returnCopy.snapshotId ||
      historyCopy.preparedLocation?.rootId !== returnCopy.preparedLocation?.rootId ||
      historyCopy.preparedLocation?.relativePath !== returnCopy.preparedLocation?.relativePath)
  ) {
    setReturnCopy(undefined);
  }
  const searchId = useId();
  const [pageNotice, setPageNotice] = useState<{ text: string; focus: boolean } | null>(null);
  const notice = useRef<HTMLParagraphElement>(null);
  useLayoutEffect(() => {
    if (pageNotice?.focus) notice.current?.focus();
  }, [pageNotice]);
  const [reconciledCursor, setReconciledCursor] = useState<string | null>(null);
  const reconciledScope = useRef<string | null>(null);
  const query = search.q ?? '';
  const [settledQuery, setSettledQuery] = useState(query);
  const appliedQuery = query ? settledQuery : '';
  const searchPending = query !== appliedQuery;
  useEffect(() => {
    if (query === settledQuery) return;
    const delay = window.setTimeout(() => setSettledQuery(query), SEARCH_DELAY_MS);
    return () => window.clearTimeout(delay);
  }, [query, settledQuery]);

  const request = libraryPageRequest({ ...search, q: appliedQuery });
  const page = useQuery({
    ...libraryPageQueryOptions(client, request, overview.revision),
    enabled: !searchPending,
  });
  const changed = page.error instanceof ApplicationError && page.error.code === 'library_changed';
  const invalidCursor =
    !!search.cursor &&
    page.error instanceof ApplicationError &&
    (changed || page.error.code === 'invalid_library_page');
  const scopeKey = JSON.stringify([client.id, request.rootId, request.availability, request.query]);
  const pageScope = JSON.stringify([scopeKey, overview.revision]);
  const previous =
    history?.scope === pageScope && history.cursor === request.cursor ? history.previous : [];

  useEffect(() => {
    if (searchPending) return;
    if (search.cursor && invalidCursor) {
      // An automatic return to page one keeps an unchanged selected file open.
      // Explicit navigation and a new scan still replace the selection scope.
      setReconciledCursor(search.cursor);
      setPageNotice({
        focus: false,
        text: changed
          ? 'The library changed. Returned to the first page of the current inventory.'
          : 'That page is no longer available. Returned to the first page.',
      });
      onSearchChange(validateLibrarySearch({ ...search, cursor: null }), true);
    }
    // Reconcile one publication race per filter scope. Explicit retry starts a new attempt.
    if (changed && !overviewFetching && reconciledScope.current !== scopeKey) {
      reconciledScope.current = scopeKey;
      void refetchOverview();
    }
  }, [
    search,
    searchPending,
    invalidCursor,
    changed,
    scopeKey,
    overviewFetching,
    refetchOverview,
    onSearchChange,
  ]);

  async function reloadPage() {
    if (!changed) {
      await page.refetch();
      return;
    }
    reconciledScope.current = null;
    await refetchOverview();
    await queryClient.invalidateQueries({ queryKey: applicationKeys.pages(client.id) });
  }

  function changeFilters(next: LibrarySearch, replace = false) {
    setPageNotice(null);
    setReconciledCursor(null);
    onSearchChange(
      validateLibrarySearch({
        ...next,
        cursor: null,
        savedAfter: search.savedAfter,
        savedQuery: search.savedQuery,
        manualShelf: search.manualShelf,
        shelfListAfter: search.shelfListAfter,
        shelfGamesAfter: search.shelfGamesAfter,
      }),
      replace,
    );
  }

  function changePage(cursor: string | null, prior: readonly (string | null)[]) {
    setReconciledCursor(null);
    void navigate({
      search: validateLibrarySearch({ ...search, cursor }),
      state: (current) => ({
        ...(cursor ? { libraryPages: { scope: pageScope, cursor, previous: prior } } : {}),
        ...(current.savedLibraryPages ? { savedLibraryPages: current.savedLibraryPages } : {}),
        ...shelfPaginationState(current),
      }),
    });
  }

  function reportRelink(fileName: string, focus: boolean, retainReview: boolean) {
    setPageNotice({ text: `Linked ${fileName} to this copy.`, focus });
    setReconciledCursor(retainReview ? (search.cursor ?? null) : null);
    if (search.cursor) {
      onSearchChange(validateLibrarySearch({ ...search, cursor: null }), true);
    }
  }

  const entries = invalidCursor || searchPending ? undefined : page.data?.entries;
  const next = page.data?.nextCursor;
  const showPagination = !!request.cursor || !!next;
  const waiting = page.isFetching || searchPending;
  const pageLabel =
    request.cursor && previous[0] !== null ? 'this page' : `page ${previous.length + 1}`;
  const viewKey = JSON.stringify([
    client.id,
    { ...request, cursor: request.cursor ?? reconciledCursor },
    overview.roots.map(({ root }) => [root.id, root.path, root.addedAt]),
    query,
  ]);
  const scanKey = libraryScanKey(overview);
  const openRefresh = usePreparedOpenOverview(client.id);
  const initialMount: InventoryResultsMount = {
    view: viewKey,
    scan: scanKey,
    mountedScan: scanKey,
    retainedOpen: openRefresh?.refreshedScan != null ? openRefresh.token : undefined,
  };
  const [previousMount, setMount] = useState(initialMount);
  let mount = previousMount;
  if (previousMount.view !== viewKey) {
    mount = initialMount;
    setMount(mount);
  } else if (previousMount.scan !== scanKey) {
    // Keep the mounted details through one scan publication from the open's own read.
    const refreshMatches =
      openRefresh &&
      openRefresh.previousScan === previousMount.scan &&
      openRefresh.refreshedScan === scanKey &&
      openRefresh.token !== previousMount.retainedOpen;
    mount = {
      view: viewKey,
      scan: scanKey,
      mountedScan: refreshMatches ? previousMount.mountedScan : scanKey,
      retainedOpen: refreshMatches ? openRefresh.token : previousMount.retainedOpen,
    };
    setMount(mount);
  }

  return (
    <>
      <div className="inventory-notice">
        <Info size={18} />
        <p>
          <strong>Inventory and compatibility are separate.</strong>
          <span>
            {client.retroAchievements
              ? 'Use Check file in File details for supported cartridges, disk images and archives.'
              : 'Open the desktop app to check local files against RetroAchievements data.'}
          </span>
        </p>
      </div>
      <div className="library-toolbar">
        <label className="search-field" htmlFor={searchId}>
          <Search size={18} />
          <span className="sr-only">Search files</span>
          <Input
            id={searchId}
            type="search"
            value={query}
            onChange={(event) => changeFilters({ ...search, q: event.target.value }, true)}
            placeholder="Find a file…"
          />
          {query && (
            <Button
              type="button"
              variant="ghost"
              onClick={() => changeFilters({ ...search, q: '' }, true)}
              aria-label="Clear search"
            >
              <X size={15} />
            </Button>
          )}
        </label>
        <label className="sr-only" htmlFor="availability">
          File availability
        </label>
        <NativeSelect
          id="availability"
          value={search.availability ?? 'all'}
          onChange={(event) => {
            const value = event.target.value;
            if (value === 'all' || value === 'present' || value === 'missing')
              changeFilters({ ...search, availability: value });
          }}
        >
          <option value="all">All files</option>
          <option value="present">Present</option>
          <option value="missing">Missing</option>
        </NativeSelect>
        <div
          className={showPagination ? 'library-page-controls has-pages' : 'library-page-controls'}
        >
          <span className="results-count" role="status">
            {entries &&
              (showPagination
                ? `${plural(entries.length, 'file')} on ${pageLabel}`
                : plural(entries.length, 'file'))}
          </span>
          {showPagination && (
            <LibraryPageNavigation
              prev={
                !waiting && previous.length > 0
                  ? () => changePage(previous.at(-1) ?? null, previous.slice(0, -1))
                  : undefined
              }
              next={
                !waiting && !invalidCursor && next
                  ? () => changePage(next, [...previous, request.cursor])
                  : undefined
              }
              first={
                !waiting && request.cursor && previous[0] !== null
                  ? () => changePage(null, [])
                  : undefined
              }
            />
          )}
        </div>
      </div>
      {pageNotice && (
        <p ref={notice} className="page-notice" role="status" tabIndex={-1}>
          {pageNotice.text}
        </p>
      )}
      <InventoryResults
        key={JSON.stringify([viewKey, mount.mountedScan])}
        entries={entries}
        returnCopy={returnCopy}
        onReturnHandled={() => setReturnCopy(undefined)}
        keepSelectionOffPage={!!reconciledCursor && !request.cursor}
        rootIndex={rootIndex}
        sample={sample}
        waiting={waiting}
        loading={page.isPending || searchPending || invalidCursor}
        error={page.isError && !invalidCursor && !waiting ? page.error : null}
        onRetry={() => void reloadPage()}
        onClearFilters={() => changeFilters({})}
        onRelinked={reportRelink}
      />
    </>
  );
}

function InventoryResults({
  entries,
  returnCopy,
  onReturnHandled,
  keepSelectionOffPage,
  rootIndex,
  sample,
  waiting,
  loading,
  error,
  onRetry,
  onClearFilters,
  onRelinked,
}: {
  entries: readonly LibraryEntry[] | undefined;
  returnCopy: LibrarySelectedCopy | undefined;
  onReturnHandled: () => void;
  keepSelectionOffPage: boolean;
  rootIndex: ReadonlyMap<string, LibraryRoot>;
  sample: boolean;
  waiting: boolean;
  loading: boolean;
  error: Error | null;
  onRetry: () => void;
  onClearFilters: () => void;
  onRelinked: (fileName: string, focus: boolean, retainReview: boolean) => void;
}) {
  const { client } = useApplication();
  const navigate = useNavigate({ from: '/library' });
  const historyCopy = useLocation({ select: (location) => location.state.librarySelectedCopy });
  // A verified preparatory open or save review can select a copy outside the current page.
  const [selection, setSelection] = useState<{
    entry: LibraryEntry;
    offPage: boolean;
    focus?: boolean;
    snapshot?: SavedSnapshot;
    reviewAttempt?: number;
  } | null>();
  async function readSaveReview(snapshotId: string, copyId: string, sha256: string) {
    const opened = await client.saveHistory?.open(snapshotId);
    if (
      opened?.entry.id !== copyId ||
      opened.entry.sha256 !== sha256 ||
      opened.snapshot.id !== snapshotId ||
      opened.snapshot.copyId !== copyId ||
      opened.snapshot.copySha256 !== sha256
    ) {
      throw new ApplicationError({
        code: 'library_changed',
        message: 'This save belongs to a copy version that is no longer available.',
      });
    }
    return opened;
  }
  const returningSnapshot = returnCopy?.snapshotId;
  const returningPrepared = returnCopy?.preparedLocation;
  const returnPrepared = useQuery({
    queryKey: [...applicationKeys.library(client.id), 'return-prepared', returnCopy],
    queryFn:
      returnCopy && returningPrepared && !returningSnapshot
        ? async ({ signal }) => {
            const request = libraryPageRequest({
              folder: returningPrepared.rootId,
              q: returningPrepared.relativePath,
            });
            let cursor = request.cursor;
            let revision: string | undefined;
            do {
              const page = await client.readLibraryPage({ ...request, cursor });
              if (signal.aborted) return null;
              if (revision !== undefined && page.revision !== revision) {
                throw new ApplicationError({
                  code: 'library_changed',
                  message: 'Library changed while reopening the prepared copy.',
                });
              }
              revision = page.revision;
              const entry = page.entries.find(
                ({ id, sha256 }) => id === returnCopy.id && sha256 === returnCopy.sha256,
              );
              if (entry) return entry;
              const next = page.nextCursor ?? null;
              if (next === cursor) break;
              cursor = next;
            } while (cursor);
            throw new ApplicationError({
              code: 'library_changed',
              message: 'The prepared copy changed or is no longer available in Library.',
            });
          }
        : skipToken,
    enabled: selection === undefined,
    networkMode: 'always',
    retry: false,
    gcTime: 0,
  });
  const returnReview = useQuery({
    queryKey: [
      ...applicationKeys.saveHistory(client.id),
      'return',
      returningSnapshot,
      returnCopy?.id,
      returnCopy?.sha256,
    ],
    queryFn:
      returnCopy && returningSnapshot
        ? () => readSaveReview(returningSnapshot, returnCopy.id, returnCopy.sha256)
        : skipToken,
    enabled: selection === undefined,
    networkMode: 'always',
    retry: false,
    gcTime: 0,
  });
  if (selection === undefined && returnReview.data) {
    setSelection({ ...returnReview.data, offPage: true, focus: true });
  } else if (selection === undefined && returnPrepared.data) {
    setSelection({ entry: returnPrepared.data, offPage: true, focus: true });
  } else if (
    selection === undefined &&
    returnCopy &&
    !returningSnapshot &&
    !returningPrepared &&
    entries &&
    !waiting &&
    !error
  ) {
    const entry = entries.find(
      ({ id, sha256 }) => id === returnCopy.id && sha256 === returnCopy.sha256,
    );
    setSelection(entry ? { entry, offPage: false, focus: true } : null);
  }
  const current = entries?.find((entry) => entry.id === selection?.entry.id);
  const selected =
    selection?.snapshot && current && current.sha256 !== selection.snapshot.copySha256
      ? null
      : selection?.snapshot && current && current.scannedAt < selection.entry.scannedAt
        ? selection.entry
        : (current ??
          (entries === undefined || keepSelectionOffPage || selection?.offPage
            ? selection?.entry
            : null));
  // Adopt a newer observation before rendering children so a loading gap cannot restore older evidence.
  if (selection && selected !== selection.entry) {
    setSelection(selected ? { ...selection, entry: selected } : null);
  }
  const content = useRef<HTMLDivElement>(null);
  const resultsRegion = useRef<HTMLDivElement>(null);
  const invoker = useRef<HTMLButtonElement | null>(null);
  const restoreFocus = useRef(false);
  const pendingReview = useRef<SaveReviewRequest | null>(null);
  const review = useMutation({
    mutationFn: ({ snapshot }: SaveReviewRequest) =>
      readSaveReview(snapshot.id, snapshot.copyId, snapshot.copySha256),
    onSuccess: (opened, request) => {
      const { snapshot, control } = request;
      if (!control) {
        setSelection((current) =>
          current?.snapshot?.id === snapshot.id
            ? { ...current, entry: opened.entry, snapshot: opened.snapshot }
            : current,
        );
        return;
      }
      if (pendingReview.current !== request || !control.isConnected) return;
      invoker.current = control;
      const focus = document.activeElement === control;
      setSelection((current) => ({
        ...opened,
        offPage: true,
        focus,
        reviewAttempt: (current?.reviewAttempt ?? 0) + 1,
      }));
      updateReturnCopy(opened.entry, opened.snapshot.id);
    },
    networkMode: 'always',
    retry: false,
  });

  useEffect(() => {
    if (returnCopy && selection !== undefined) onReturnHandled();
  }, [onReturnHandled, returnCopy, selection]);

  function updateReturnCopy(entry?: LibraryEntry, snapshotId?: string, prepared = false) {
    if (!historyCopy && !snapshotId && !prepared) return;
    void navigate({
      search: true,
      replace: true,
      resetScroll: false,
      state: ({ librarySelectedCopy: _previous, ...current }) =>
        entry
          ? {
              ...current,
              librarySelectedCopy: {
                id: entry.id,
                sha256: entry.sha256,
                ...(snapshotId ? { snapshotId } : {}),
                ...(prepared
                  ? {
                      preparedLocation: { rootId: entry.rootId, relativePath: entry.relativePath },
                    }
                  : {}),
              },
            }
          : current,
    });
  }
  useLayoutEffect(() => {
    if (selected || !restoreFocus.current) return;
    restoreFocus.current = false;
    const opener = invoker.current;
    invoker.current = null;
    const file = opener?.closest('tr')?.querySelector<HTMLButtonElement>('.file-choice');
    const target = [opener, file, resultsRegion.current].find(
      (candidate) => candidate?.isConnected && candidate.getClientRects().length > 0,
    );
    target?.focus({ preventScroll: true });
    target?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
  }, [selected]);
  useLayoutEffect(() => {
    const results = content.current;
    return () => {
      if (results?.contains(document.activeElement)) results.closest('main')?.focus();
    };
  }, []);
  return (
    <div ref={content} className={`library-content ${selected ? 'has-selection' : ''}`}>
      <div
        ref={resultsRegion}
        className="file-list-region"
        role="region"
        aria-label="Library results"
        tabIndex={-1}
        aria-busy={waiting}
      >
        {returningSnapshot && selection === undefined && returnReview.isError && (
          <PageReadFailure
            error={returnReview.error}
            retained={false}
            retry={() => void returnReview.refetch()}
          />
        )}
        {returningPrepared && selection === undefined && returnPrepared.isError && (
          <PageReadFailure
            error={returnPrepared.error}
            retained={false}
            retry={() => void returnPrepared.refetch()}
          />
        )}
        {returningPrepared && selection === undefined && returnPrepared.isFetching && (
          <p role="status">Opening the prepared copy…</p>
        )}
        {client.saveHistory && (
          <LibrarySaveHistory
            clientId={client.id}
            service={client.saveHistory}
            opening={review.isPending ? review.variables.snapshot.id : undefined}
            openError={review.variables === pendingReview.current ? review.error : null}
            onReview={({ snapshot }, control) => {
              const request = { snapshot, control };
              pendingReview.current = request;
              review.mutate(request);
            }}
          />
        )}
        {error && (
          <PageReadFailure error={error} retained={entries !== undefined} retry={onRetry} />
        )}
        {loading && (
          <div className="loading-library">
            <IndeterminateProgress label="Opening this page" /> Opening this page…
          </div>
        )}
        {entries?.length === 0 ? (
          <div className="no-results">
            <Search size={30} />
            <h2>No files match</h2>
            <p>Try a different name or clear your filters.</p>
            <Button type="button" variant="secondary" onClick={onClearFilters}>
              Clear filters
            </Button>
          </div>
        ) : (
          entries && (
            <FileTable
              entries={entries}
              rootIndex={rootIndex}
              selectedId={selected?.id ?? null}
              onSelect={(entry, control) => {
                pendingReview.current = null;
                invoker.current = control;
                setSelection({ entry, offPage: false });
                updateReturnCopy(entry);
              }}
            />
          )
        )}
        <div className="inventory-footer">
          <ShieldCheck size={15} />
          <span>
            {sample
              ? 'Sample inventory · no connection to your files or RetroAchievements'
              : 'Scans record file locations and fingerprints.'}
          </span>
        </div>
      </div>
      {selected && (
        <FileDetails
          key={`${selected.id}-${selected.sha256}-${selection?.snapshot?.id ?? ''}-${selection?.reviewAttempt ?? 0}`}
          entry={selected}
          sample={sample}
          onRelinked={async (fileName, focus) => {
            const snapshot = selection?.snapshot;
            if (snapshot) {
              // Relink already succeeded. A read failure is reported by the save review.
              await review.mutateAsync({ snapshot }).catch(() => undefined);
            }
            onRelinked(fileName, focus, snapshot !== undefined);
          }}
          focusDirect={selection?.offPage ? selection.focus : undefined}
          saveSnapshot={selection?.snapshot}
          linkedSaveRead={
            selection?.snapshot &&
            !review.variables?.control &&
            review.variables?.snapshot.id === selection.snapshot.id &&
            (review.isPending || review.isError)
              ? {
                  error: review.error,
                  pending: review.isPending,
                  retry: () => {
                    if (selection.snapshot) review.mutate({ snapshot: selection.snapshot });
                  },
                }
              : undefined
          }
          focusOnReturn={selection?.offPage === false && selection.focus === true}
          onPreparedOpened={(entry, focus) => {
            pendingReview.current = null;
            setSelection({ entry, offPage: true, focus });
            updateReturnCopy(entry, undefined, true);
          }}
          onClose={() => {
            pendingReview.current = null;
            restoreFocus.current = true;
            setSelection(null);
            updateReturnCopy();
          }}
        />
      )}
    </div>
  );
}
