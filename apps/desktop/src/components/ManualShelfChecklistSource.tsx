import { useIsMutating, useQuery } from '@tanstack/react-query';
import { useId, useRef, useState } from 'react';

import { Button } from '@/components/ui/button';

import { errorMessage } from '../lib/errors';
import { formatChecklistReference, formatDate } from '../lib/format';
import {
  applicationKeys,
  type ManualShelvesClient,
  type ShelfChecklistRevisionClient,
} from '../lib/library-queries';
import { LibraryPageNavigation } from './LibraryPageNavigation';
import { ManualShelfChecklistRevision } from './ManualShelfChecklistRevision';

type Props = {
  clientId: string;
  shelfId: string;
  read: ManualShelvesClient['checklistSource'];
  revisions: ShelfChecklistRevisionClient | null;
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

function ChecklistSourcePages({ clientId, shelfId, read, revisions }: Props) {
  const heading = useId();
  const headingRef = useRef<HTMLHeadingElement>(null);
  const openedRevision = useRef<number | null>(null);
  const [offset, setOffset] = useState(0);
  const [pinRead, setPinRead] = useState(0);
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
      // The first successful read fixes the exact revision for this open view.
      if (!signal.aborted && source) openedRevision.current ??= source.revision;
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

  return (
    <section className="manual-shelf-checklist-content" aria-labelledby={heading}>
      <h3 id={heading} tabIndex={-1} ref={headingRef}>
        Saved checklist source
      </h3>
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
      {revisions && (
        <ManualShelfChecklistRevision
          clientId={clientId}
          shelfId={shelfId}
          canStart={Boolean(source)}
          adoptionKey={adoptionKey}
          service={revisions}
          onUnavailableClose={() => headingRef.current?.focus()}
          onAdopted={(revision) => {
            openedRevision.current = revision;
            setOffset(0);
            setPinRead((value) => value + 1);
          }}
        />
      )}
    </section>
  );
}
