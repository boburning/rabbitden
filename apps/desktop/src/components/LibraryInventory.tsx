import { Button } from '@/components/ui/button';
import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { AlertCircle, ChevronLeft, ChevronRight, Info, Search, ShieldCheck, X } from 'lucide-react';
import { Input } from './ui/input';
import { NativeSelect, NativeSelectOption } from './ui/native-select';
import type { LibraryRoot } from '@rabbitden/contracts';
import { FileDetails } from './FileDetails';
import { FileTable } from './FileTable';
import { plural } from '../lib/format';
import type { LibrarySearch } from '../lib/library-search';
import { useApplication } from '../lib/application-context';
import { ApplicationError, errorMessage } from '../lib/errors';
import { applicationKeys, libraryPageQueryOptions } from '../lib/library-queries';
import { IndeterminateProgress } from './ui/indeterminate-progress';

const PAGE_SIZE = 50;
const SEARCH_DELAY_MS = 180;
const FIRST_PAGE: readonly string[] = [];

interface Props {
  revision: string;
  rootIndex: ReadonlyMap<string, LibraryRoot>;
  search: LibrarySearch;
  onSearchChange: (search: LibrarySearch, replace?: boolean) => void;
  sample: boolean;
}

function PageNavigation({
  prev,
  next,
}: {
  prev: (() => void) | undefined;
  next: (() => void) | undefined;
}) {
  const navigation = useRef<HTMLElement>(null);
  useLayoutEffect(() => {
    const region = navigation.current;
    return () => {
      if (region?.contains(document.activeElement)) region.closest('main')?.focus();
    };
  }, []);
  return (
    <nav ref={navigation} className="library-pagination" aria-label="Library pages">
      <Button
        type="button"
        variant="secondary"
        size="sm"
        disabled={!prev}
        focusableWhenDisabled
        onClick={prev}
      >
        <ChevronLeft size={16} /> Previous page
      </Button>
      <Button
        type="button"
        variant="secondary"
        size="sm"
        disabled={!next}
        focusableWhenDisabled
        onClick={next}
      >
        Next page <ChevronRight size={16} />
      </Button>
    </nav>
  );
}

function PageReadFailure({ error, retry }: { error: Error; retry: () => void }) {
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
    <div className="message warning-message" role="alert">
      <AlertCircle size={20} />
      <div>
        <strong>Couldn’t read this page</strong>
        <p>{errorMessage(error)}</p>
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

export function LibraryInventory({ revision, rootIndex, search, onSearchChange, sample }: Props) {
  const { client } = useApplication();
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [pagination, setPagination] = useState<{
    scope: string;
    cursors: readonly string[];
  } | null>(null);
  const queryClient = useQueryClient();
  const query = search.q ?? '';
  const [settledQuery, setSettledQuery] = useState(query);
  const appliedQuery = query ? settledQuery : '';
  const searchPending = query !== appliedQuery;
  useEffect(() => {
    // Let a burst of keystrokes settle before starting another SQLite search.
    if (query === settledQuery) return;
    const delay = window.setTimeout(() => setSettledQuery(query), SEARCH_DELAY_MS);
    return () => window.clearTimeout(delay);
  }, [query, settledQuery]);
  const availability = search.availability === 'all' ? null : (search.availability ?? null);
  const rootId = search.folder ?? null;
  const scope = JSON.stringify([revision, rootId, availability, appliedQuery]);
  const activePagination = pagination?.scope === scope ? pagination : null;
  const cursors = activePagination?.cursors ?? FIRST_PAGE;
  const page = useQuery({
    ...libraryPageQueryOptions(client, revision, {
      rootId,
      availability,
      query: appliedQuery || null,
      pageSize: PAGE_SIZE,
      cursor: cursors.at(-1) ?? null,
    }),
    enabled: !searchPending,
  });
  useEffect(() => {
    if (page.error instanceof ApplicationError && page.error.code === 'library_changed') {
      void queryClient.invalidateQueries({ queryKey: applicationKeys.library(client.id) });
    }
  }, [client.id, page.error, queryClient]);
  const entries = searchPending ? undefined : page.data?.entries;
  const selected = entries?.find((entry) => entry.id === selectedId);
  const next = page.data?.nextCursor;
  const showPagination = !!next || activePagination !== null;
  const waiting = page.isFetching || searchPending;
  const changePage = (target: readonly string[]) => {
    setSelectedId(null);
    setPagination({ scope, cursors: target });
  };
  const changeFilters = (next: LibrarySearch, replace?: boolean) => {
    setPagination(null);
    onSearchChange(next, replace);
  };
  const changeQuery = (next: string) => changeFilters({ ...search, q: next }, true);

  return (
    <>
      <div className="inventory-notice">
        <Info size={18} />
        <p>
          <strong>Files inventoried. Compatibility not checked yet.</strong>
          <span>
            RetroAchievements identification is a separate step and is not implemented in this
            build.
          </span>
        </p>
      </div>
      <div className="library-toolbar">
        <label className="search-field">
          <Search size={18} />
          <span className="sr-only">Search files</span>
          <Input
            type="search"
            value={query}
            onChange={(event) => changeQuery(event.target.value)}
            placeholder="Find a file…"
          />
          {query && (
            <Button
              type="button"
              variant="ghost"
              onClick={() => changeQuery('')}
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
          value={availability ?? 'all'}
          onChange={(event) => {
            const value = event.target.value;
            if (value === 'all' || value === 'present' || value === 'missing')
              changeFilters({ ...search, availability: value });
          }}
        >
          <NativeSelectOption value="all">All files</NativeSelectOption>
          <NativeSelectOption value="present">Present</NativeSelectOption>
          <NativeSelectOption value="missing">Missing</NativeSelectOption>
        </NativeSelect>
        <div
          className={showPagination ? 'library-page-controls has-pages' : 'library-page-controls'}
        >
          <span className="results-count" role="status">
            {entries &&
              !searchPending &&
              (showPagination
                ? `${plural(entries.length, 'file')} on page ${cursors.length + 1}`
                : plural(entries.length, 'file'))}
          </span>
          {showPagination && (
            <PageNavigation
              prev={
                !waiting && cursors.length > 0 ? () => changePage(cursors.slice(0, -1)) : undefined
              }
              next={!waiting && next ? () => changePage([...cursors, next]) : undefined}
            />
          )}
        </div>
      </div>
      <div className={`library-content ${selected ? 'has-selection' : ''}`}>
        <div
          className="file-list-region"
          role="region"
          aria-label="Library results"
          tabIndex={-1}
          aria-busy={waiting}
        >
          {page.isError && !waiting && (
            <PageReadFailure error={page.error} retry={() => void page.refetch()} />
          )}
          {(page.isPending || searchPending) && (
            <div className="loading-library">
              <IndeterminateProgress label="Opening this page" /> Opening this page…
            </div>
          )}
          {entries?.length === 0 ? (
            <div className="no-results">
              <Search size={30} />
              <h2>No files match</h2>
              <p>Try a different name or clear your filters.</p>
              <Button type="button" variant="secondary" onClick={() => changeFilters({})}>
                Clear filters
              </Button>
            </div>
          ) : (
            entries && (
              <FileTable
                entries={entries}
                rootIndex={rootIndex}
                selectedId={selectedId}
                onSelect={setSelectedId}
              />
            )
          )}
          <div className="inventory-footer">
            <ShieldCheck size={15} />
            <span>
              {sample
                ? 'Sample inventory · no connection to your files or RetroAchievements'
                : 'Read-only inventory · original files are never modified'}
            </span>
          </div>
        </div>
        {selected && (
          <FileDetails
            key={`${selected.id}-${selected.sha256}`}
            entry={selected}
            sample={sample}
            onClose={() => setSelectedId(null)}
          />
        )}
      </div>
    </>
  );
}
