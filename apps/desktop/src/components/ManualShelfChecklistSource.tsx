import { useIsMutating, useQuery } from '@tanstack/react-query';
import { useId, useRef, useState } from 'react';

import { Button } from '@/components/ui/button';

import { errorMessage } from '../lib/errors';
import { formatChecklistReference, formatDate } from '../lib/format';
import {
  applicationKeys,
  type ManualShelvesClient,
  type ShelfChecklistExportClient,
  type ShelfChecklistRevisionClient,
} from '../lib/library-queries';
import { LibraryPageNavigation } from './LibraryPageNavigation';
import { ManualShelfChecklistExport } from './ManualShelfChecklistExport';
import { ManualShelfChecklistRevision } from './ManualShelfChecklistRevision';

type Props = {
  clientId: string;
  shelfId: string;
  read: ManualShelvesClient['checklistSource'];
  revisions: ShelfChecklistRevisionClient | null;
  exportReference?: ShelfChecklistExportClient | undefined;
};

const PAGE_SIZE = 30;

export function ManualShelfChecklistSource(props: Props) {
  const id = useId();
  const [open, setOpen] = useState(false);
  return (
    <div className="manual-shelf-checklist">
      <Button
        type="button"
        size="sm"
        variant="secondary"
        aria-expanded={open}
        aria-controls={id}
        onClick={() => setOpen(!open)}
      >
        View saved checklist
      </Button>
      <div id={id} hidden={!open}>
        {open && <ChecklistSourcePages {...props} />}
      </div>
    </div>
  );
}

function ChecklistSourcePages({ clientId, shelfId, read, revisions, exportReference }: Props) {
  const heading = useId();
  const headingRef = useRef<HTMLHeadingElement>(null);
  const openedRevision = useRef<number | null>(null);
  const [offset, setOffset] = useState(0);
  const [pinRead, setPinRead] = useState(0);
  const [latestKnownRevision, setLatestKnownRevision] = useState<number | null>(null);
  const adoptionKey = [
    ...applicationKeys.manualShelves(clientId),
    'adopt-checklist-revision',
    shelfId,
  ] as const;
  const adopting = useIsMutating({ mutationKey: adoptionKey, exact: true }) > 0;
  const result = useQuery({
    queryKey: [
      ...applicationKeys.manualShelves(clientId),
      'checklist-source',
      shelfId,
      heading,
      offset,
      pinRead,
    ],
    queryFn: async ({ signal }) => {
      const revision = openedRevision.current;
      const source = await read(shelfId, revision, offset);
      // An explicit latest read fixes the exact revision for this open view.
      if (!signal.aborted && source && revision === null && openedRevision.current === null) {
        openedRevision.current = source.revision;
        setLatestKnownRevision(source.revision);
      }
      return { source, revision };
    },
    enabled: !adopting,
    gcTime: 0,
    networkMode: 'always',
    retry: false,
    refetchOnWindowFocus: false,
  });
  const source = result.isSuccess ? result.data.source : undefined;
  const next = source?.nextOffset;
  const shown = source?.groups.reduce((count, group) => count + group.entries.length, 0) ?? 0;

  function selectRevision(revision: number | null) {
    openedRevision.current = revision;
    setOffset(0);
    setPinRead((value) => value + 1);
  }

  function browseRevision(revision: number | null) {
    headingRef.current?.focus();
    selectRevision(revision);
  }

  return (
    <section className="manual-shelf-checklist-content" aria-labelledby={heading}>
      <h3 id={heading} tabIndex={-1} ref={headingRef}>
        Saved checklist source
      </h3>
      {latestKnownRevision !== null && (
        <nav className="manual-shelf-checklist-revisions" aria-label="Checklist revisions">
          {latestKnownRevision > 1 && (
            <>
              <Button
                type="button"
                size="sm"
                variant="secondary"
                disabled={!source || source.revision <= 1 || result.isFetching || adopting}
                focusableWhenDisabled
                onClick={() => {
                  if (source) browseRevision(source.revision - 1);
                }}
              >
                Earlier revision
              </Button>
              <Button
                type="button"
                size="sm"
                variant="secondary"
                disabled={
                  !source || source.revision >= latestKnownRevision || result.isFetching || adopting
                }
                focusableWhenDisabled
                onClick={() => {
                  if (source) browseRevision(source.revision + 1);
                }}
              >
                Later revision
              </Button>
            </>
          )}
          <Button
            type="button"
            size="sm"
            variant="secondary"
            disabled={result.isFetching || adopting}
            focusableWhenDisabled
            onClick={() => browseRevision(null)}
          >
            Open latest revision
          </Button>
        </nav>
      )}
      {result.isPending && <p role="status">Reading saved checklist…</p>}
      {result.isError && (
        <>
          <p role="alert">{errorMessage(result.error)}</p>
          <Button
            type="button"
            size="sm"
            variant="secondary"
            onClick={() => {
              headingRef.current?.focus();
              void result.refetch();
            }}
            disabled={result.isFetching}
            focusableWhenDisabled
          >
            Retry saved checklist
          </Button>
        </>
      )}
      {source === null && (
        <p>
          {result.data?.revision === null
            ? 'This shelf has no saved checklist.'
            : 'This revision is unavailable.'}
        </p>
      )}
      {source && (
        <>
          <p role="status">
            <bdi>{source.targetAccount}</bdi> · Revision {source.revision} ·{' '}
            <time dateTime={source.savedAt}>{formatDate(source.savedAt)}</time>
            {shown > 0 && ` · ${offset + 1}–${offset + shown} of ${source.referenceCount}`}
          </p>
          {source.groups.map((group, index) => (
            <div key={index}>
              {group.heading && (
                <h4>
                  <bdi>{group.heading}</bdi>
                </h4>
              )}
              <ol start={group.firstPosition}>
                {group.entries.map((entry, position) => (
                  <li key={position}>
                    {formatChecklistReference(entry.reference)}
                    <span>
                      {entry.includedWhenSaved ? 'On shelf when saved' : 'Source only when saved'}
                      {entry.backing && (
                        <>
                          {' · '}Backing game {entry.backing.gameId} ·{' '}
                          <time dateTime={entry.backing.capturedAt}>
                            {formatDate(entry.backing.capturedAt)}
                          </time>
                        </>
                      )}
                    </span>
                  </li>
                ))}
              </ol>
            </div>
          ))}
          {source.groups.length === 0 && <p>No references on this page.</p>}
        </>
      )}
      {(offset > 0 || next != null) && (
        <LibraryPageNavigation
          label="Saved checklist pages"
          first={source && offset > 0 ? () => setOffset(0) : undefined}
          prev={source && offset > 0 ? () => setOffset(Math.max(0, offset - PAGE_SIZE)) : undefined}
          next={next != null ? () => setOffset(next) : undefined}
        />
      )}
      {exportReference && (source || latestKnownRevision !== null) && (
        <ManualShelfChecklistExport
          clientId={clientId}
          shelfId={shelfId}
          shownRevision={source && !result.isFetching && !adopting ? source.revision : null}
          saveReference={exportReference}
        />
      )}
      {revisions && (
        <ManualShelfChecklistRevision
          clientId={clientId}
          shelfId={shelfId}
          canStart={Boolean(source)}
          adoptionKey={adoptionKey}
          service={revisions}
          onUnavailableClose={() => headingRef.current?.focus()}
          onAdopted={(revision) => {
            setLatestKnownRevision((known) => Math.max(known ?? revision, revision));
            selectRevision(revision);
          }}
        />
      )}
    </section>
  );
}
