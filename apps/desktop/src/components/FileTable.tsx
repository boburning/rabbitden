import type { LibraryEntry, LibraryRoot } from '@rabbitden/contracts';
import { ChevronRight, File } from 'lucide-react';
import { useId, useLayoutEffect, useRef } from 'react';

import { Button } from '@/components/ui/button';

import { folderName, formatBytes } from '../lib/format';

interface Props {
  entries: readonly LibraryEntry[];
  rootIndex: ReadonlyMap<string, LibraryRoot>;
  selectedId: string | null;
  onSelect: (entry: LibraryEntry, invoker: HTMLButtonElement) => void;
}

export function FileTable({ entries, rootIndex, selectedId, onSelect }: Props) {
  const captionId = useId();
  const scrollportRef = useRef<HTMLDivElement>(null);
  const headerRef = useRef<HTMLTableSectionElement>(null);

  useLayoutEffect(() => {
    const scrollport = scrollportRef.current;
    const header = headerRef.current;
    if (!scrollport || !header) return;
    const measureHeader = () => {
      scrollport.style.setProperty('--file-table-header-height', `${header.offsetHeight}px`);
    };
    const observer = new ResizeObserver(measureHeader);
    measureHeader();
    observer.observe(header, { box: 'border-box' });
    return () => observer.disconnect();
  }, []);

  return (
    <div
      ref={scrollportRef}
      className="file-table-wrap"
      tabIndex={0}
      role="region"
      aria-labelledby={captionId}
    >
      <table className="file-table">
        <caption id={captionId} className="sr-only">
          Indexed files and their last observed availability
        </caption>
        <thead ref={headerRef}>
          <tr>
            <th scope="col">File</th>
            <th scope="col" className="folder-column">
              Folder
            </th>
            <th scope="col" className="size-column">
              Size
            </th>
            <th scope="col">Availability</th>
            <th scope="col">
              <span className="sr-only">Details</span>
            </th>
          </tr>
        </thead>
        <tbody>
          {entries.map((entry) => (
            <FileRow
              key={entry.id}
              entry={entry}
              rootName={folderName(rootIndex.get(entry.rootId)?.path || '')}
              selected={selectedId === entry.id}
              onSelect={(invoker) => onSelect(entry, invoker)}
            />
          ))}
        </tbody>
      </table>
    </div>
  );
}

function FileRow({
  entry,
  rootName,
  selected,
  onSelect,
}: {
  entry: LibraryEntry;
  rootName: string;
  selected: boolean;
  onSelect: (invoker: HTMLButtonElement) => void;
}) {
  const missing = entry.availability === 'missing';
  return (
    <tr className={selected ? 'selected' : ''}>
      <td>
        <Button
          type="button"
          variant="unstyled"
          className="file-choice"
          onClick={(event) => onSelect(event.currentTarget)}
          aria-pressed={selected}
        >
          <span className={`file-symbol ${missing ? 'is-missing' : ''}`}>
            <File size={21} strokeWidth={1.6} />
          </span>
          <span className="file-label">
            <strong>{entry.fileName}</strong>
            <span>
              {entry.extension?.toUpperCase() || 'FILE'}
              <span className="mobile-file-size"> · {formatBytes(entry.sizeBytes)}</span>
            </span>
          </span>
        </Button>
      </td>
      <td className="folder-column">{rootName}</td>
      <td className="size-column tabular">{formatBytes(entry.sizeBytes)}</td>
      <td>
        <span className={`availability ${missing ? 'is-missing' : ''}`}>
          <span className="status-dot" />
          {missing ? 'Missing' : 'Present'}
        </span>
      </td>
      <td>
        <Button
          variant="ghost"
          className="row-detail"
          type="button"
          onClick={(event) => onSelect(event.currentTarget)}
          aria-label={`View details for ${entry.fileName}`}
        >
          <ChevronRight size={17} />
        </Button>
      </td>
    </tr>
  );
}
