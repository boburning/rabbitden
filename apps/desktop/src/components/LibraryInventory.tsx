import type { LibraryEntry, LibraryRoot } from '@rabbitden/contracts';
import { useQuery, useQueryClient } from '@tanstack/react-query';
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
} from '../lib/library-queries';
import {
  libraryPageRequest,
  manualShelfPaginationState,
  validateLibrarySearch,
} from '../lib/library-search';
import type { LibrarySearch } from '../lib/library-search';
import { FileDetails } from './FileDetails';
import { FileTable } from './FileTable';
import { LibraryPageNavigation } from './LibraryPageNavigation';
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
    (historyCopy?.id !== returnCopy.id || historyCopy.sha256 !== returnCopy.sha256)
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
        ...manualShelfPaginationState(current),
      }),
    });
  }

  function reportRelink(fileName: string, focus: boolean) {
    setPageNotice({ text: `Linked ${fileName} to this copy.`, focus });
    setReconciledCursor(null);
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
  returnCopy: Pick<LibraryEntry, 'id' | 'sha256'> | undefined;
  onReturnHandled: () => void;
  keepSelectionOffPage: boolean;
  rootIndex: ReadonlyMap<string, LibraryRoot>;
  sample: boolean;
  waiting: boolean;
  loading: boolean;
  error: Error | null;
  onRetry: () => void;
  onClearFilters: () => void;
  onRelinked: (fileName: string, focus: boolean) => void;
}) {
  const navigate = useNavigate({ from: '/library' });
  const historyCopy = useLocation({ select: (location) => location.state.librarySelectedCopy });
  // A prepared copy can be opened directly even when it falls outside the current page.
  const [selection, setSelection] = useState<{
    entry: LibraryEntry;
    prepared: boolean;
    focus?: boolean;
  } | null>();
  if (selection === undefined && returnCopy && entries && !waiting && !error) {
    const entry = entries.find(
      ({ id, sha256 }) => id === returnCopy.id && sha256 === returnCopy.sha256,
    );
    setSelection(entry ? { entry, prepared: false, focus: true } : null);
  }
  const current = entries?.find((entry) => entry.id === selection?.entry.id);
  const selected =
    current ??
    (entries === undefined || keepSelectionOffPage || selection?.prepared
      ? selection?.entry
      : null);
  // Adopt a newer observation before rendering children so a loading gap cannot restore older evidence.
  if (selection && selected !== selection.entry) {
    setSelection(selected ? { ...selection, entry: selected } : null);
  }
  const content = useRef<HTMLDivElement>(null);
  const resultsRegion = useRef<HTMLDivElement>(null);
  const invoker = useRef<HTMLButtonElement | null>(null);
  const restoreFocus = useRef(false);

  useEffect(() => {
    if (returnCopy && selection !== undefined) onReturnHandled();
  }, [onReturnHandled, returnCopy, selection]);

  function updateReturnCopy(entry?: LibraryEntry) {
    if (!historyCopy) return;
    void navigate({
      search: true,
      replace: true,
      resetScroll: false,
      state: ({ librarySelectedCopy: _previous, ...current }) =>
        entry
          ? { ...current, librarySelectedCopy: { id: entry.id, sha256: entry.sha256 } }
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
                invoker.current = control;
                setSelection({ entry, prepared: false });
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
          key={`${selected.id}-${selected.sha256}`}
          entry={selected}
          sample={sample}
          onRelinked={onRelinked}
          focusPrepared={selection?.prepared ? selection.focus : undefined}
          focusOnReturn={selection?.prepared === false && selection.focus === true}
          onPreparedOpened={(entry, focus) => {
            setSelection({ entry, prepared: true, focus });
            updateReturnCopy();
          }}
          onClose={() => {
            restoreFocus.current = true;
            setSelection(null);
            updateReturnCopy();
          }}
        />
      )}
    </div>
  );
}
