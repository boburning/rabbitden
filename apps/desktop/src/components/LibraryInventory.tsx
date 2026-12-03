import { Button } from '@/components/ui/button';
import { useMemo, useState } from 'react';
import { Info, Search, ShieldCheck, X } from 'lucide-react';
import { Input } from './ui/input';
import { NativeSelect, NativeSelectOption } from './ui/native-select';
import type { LibraryEntry, LibraryRoot } from '@rabbitden/contracts';
import { FileDetails } from './FileDetails';
import { FileTable } from './FileTable';
import { plural } from '../lib/format';
import type { LibrarySearch } from '../lib/library-search';

interface Props {
  entries: readonly LibraryEntry[];
  rootIndex: ReadonlyMap<string, LibraryRoot>;
  search: LibrarySearch;
  onSearchChange: (search: LibrarySearch, replace?: boolean) => void;
  sample: boolean;
}

export function LibraryInventory({ entries, rootIndex, search, onSearchChange, sample }: Props) {
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const query = search.q ?? '';
  const availability = search.availability ?? 'all';
  const selectedRoot = search.folder;
  const visibleEntries = useMemo(() => {
    const normalizedQuery = query.trim().toLocaleLowerCase();
    return entries.filter((entry) => {
      if (selectedRoot && entry.rootId !== selectedRoot) return false;
      if (availability !== 'all' && entry.availability !== availability) return false;
      return `${entry.fileName} ${entry.relativePath}`
        .toLocaleLowerCase()
        .includes(normalizedQuery);
    });
  }, [entries, selectedRoot, query, availability]);
  // A changed scope must never leave an unrelated file open in the detail panel.
  const selected = visibleEntries.find((entry) => entry.id === selectedId);
  const changeQuery = (next: string) => onSearchChange({ ...search, q: next }, true);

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
          value={availability}
          onChange={(event) => {
            const value = event.target.value;
            if (value === 'all' || value === 'present' || value === 'missing')
              onSearchChange({ ...search, availability: value });
          }}
        >
          <NativeSelectOption value="all">All files</NativeSelectOption>
          <NativeSelectOption value="present">Present</NativeSelectOption>
          <NativeSelectOption value="missing">Missing</NativeSelectOption>
        </NativeSelect>
        <span className="results-count" aria-live="polite">
          {plural(visibleEntries.length, 'file')}
        </span>
      </div>
      <div className={`library-content ${selected ? 'has-selection' : ''}`}>
        <div className="file-list-region">
          {visibleEntries.length === 0 ? (
            <div className="no-results">
              <Search size={30} />
              <h2>No files match</h2>
              <p>Try a different name or clear your filters.</p>
              <Button type="button" variant="secondary" onClick={() => onSearchChange({})}>
                Clear filters
              </Button>
            </div>
          ) : (
            <FileTable
              entries={visibleEntries}
              rootIndex={rootIndex}
              selectedId={selectedId}
              onSelect={setSelectedId}
            />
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
