import { useIsMutating, useMutation, useQueryClient } from '@tanstack/react-query';
import { useId, useLayoutEffect, useRef, useState } from 'react';

import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';

import { errorMessage } from '../lib/errors';
import { formatChecklistReference } from '../lib/format';
import { applicationKeys, type ShelfChecklistRevisionClient } from '../lib/library-queries';
import { LibraryPageNavigation } from './LibraryPageNavigation';

type Service = ShelfChecklistRevisionClient;
type Review = NonNullable<Awaited<ReturnType<Service['compare']>>>;
type ReferenceRow = {
  group?: number;
  heading?: string | null;
  reference: Review['addedReferences'][number];
};
const PAGE_SIZE = 30;

export function ManualShelfChecklistRevision({
  clientId,
  shelfId,
  adoptionKey,
  service,
  canStart,
  onAdopted,
  onUnavailableClose,
}: {
  clientId: string;
  shelfId: string;
  adoptionKey: readonly unknown[];
  service: Service;
  canStart: boolean;
  onAdopted: (revision: number) => void;
  onUnavailableClose: () => void;
}) {
  const [open, setOpen] = useState(false);
  const [hasLink, setHasLink] = useState(false);
  const id = useId();
  const trigger = useRef<HTMLButtonElement>(null);
  const input = useRef<HTMLInputElement>(null);
  const receipt = useRef<HTMLParagraphElement>(null);
  const restoreFocus = useRef(false);
  const cache = useQueryClient();
  const comparisonKey = [...adoptionKey, 'compare', id] as const;
  const adopting = useIsMutating({ mutationKey: adoptionKey, exact: true }) > 0;
  const comparing = useIsMutating({ mutationKey: comparisonKey, exact: true }) > 0;
  const compare = useMutation({
    mutationKey: comparisonKey,
    mutationFn: () => service.compare(shelfId, input.current?.value ?? ''),
    networkMode: 'always',
    retry: false,
    gcTime: 0,
  });
  const adopt = useMutation({
    mutationKey: adoptionKey,
    mutationFn: ({ link, token }: { link: string; token: string }) =>
      service.adopt(shelfId, link, token),
    networkMode: 'always',
    retry: false,
    gcTime: 0,
    onSuccess: async ({ revision }) => {
      onAdopted(revision);
      const reads = { queryKey: [...applicationKeys.manualShelves(clientId), 'games', shelfId] };
      await cache.cancelQueries(reads);
      void cache.invalidateQueries(reads, { cancelRefetch: false });
    },
  });
  const reviewed = compare.data;
  const changed = reviewed && reviewed.pinned.sourceUrl !== reviewed.candidate.sourceUrl;

  useLayoutEffect(() => {
    if (open) input.current?.focus();
  }, [open]);

  useLayoutEffect(() => {
    if (!open && restoreFocus.current) {
      restoreFocus.current = false;
      if (trigger.current) trigger.current.focus();
      else onUnavailableClose();
    }
  }, [open, onUnavailableClose]);

  useLayoutEffect(() => {
    if (adopt.isSuccess && document.activeElement === document.body) receipt.current?.focus();
  }, [adopt.isSuccess]);

  function close() {
    if (cache.isMutating({ mutationKey: adoptionKey, exact: true })) return;
    compare.reset();
    adopt.reset();
    setHasLink(false);
    restoreFocus.current = true;
    setOpen(false);
  }

  if (!open) {
    return (
      canStart && (
        <Button
          ref={trigger}
          type="button"
          size="sm"
          variant="secondary"
          onClick={() => setOpen(true)}
        >
          Review new checklist link
        </Button>
      )
    );
  }

  return (
    <section className="manual-shelf-checklist-review" aria-labelledby={`${id}-heading`}>
      <h4 id={`${id}-heading`}>Review checklist revision</h4>
      <form
        onSubmit={(event) => {
          event.preventDefault();
          if (
            !input.current?.value.trim() ||
            cache.isMutating({ mutationKey: comparisonKey, exact: true }) ||
            cache.isMutating({ mutationKey: adoptionKey, exact: true })
          )
            return;
          adopt.reset();
          compare.mutate();
        }}
      >
        <label htmlFor={id}>Proposed RetroAchievements checklist link</label>
        <Input
          ref={input}
          id={id}
          inputMode="url"
          autoComplete="off"
          autoCapitalize="none"
          spellCheck={false}
          readOnly={adopting || comparing}
          onChange={(event) => {
            setHasLink(Boolean(event.currentTarget.value.trim()));
            compare.reset();
            adopt.reset();
          }}
        />
        <Button
          type="submit"
          size="sm"
          variant="secondary"
          disabled={!hasLink || adopting || comparing}
          focusableWhenDisabled
        >
          {comparing ? 'Comparing link…' : 'Compare link'}
        </Button>
      </form>
      {compare.isError && <p role="alert">{errorMessage(compare.error)}</p>}
      {compare.isSuccess && reviewed === null && (
        <p role="status">This shelf has no saved checklist.</p>
      )}
      {adopt.isError && <p role="alert">{errorMessage(adopt.error)}</p>}
      {adopt.isSuccess && (
        <p ref={receipt} tabIndex={-1} role="status">
          {adopt.data.updated
            ? `Checklist revision ${adopt.data.revision} adopted.`
            : `Checklist revision ${adopt.data.revision} is already pinned.`}
        </p>
      )}
      {reviewed && !adopt.isSuccess && (
        <>
          <p role="status">
            {changed
              ? `Compared with pinned revision ${reviewed.pinnedRevision}.`
              : 'This checklist is already pinned.'}
          </p>
          {changed && (
            <>
              <RevisionComparison key={compare.submittedAt} review={reviewed} />
              <p>
                Your shelf retains its games and personal order. New saved Library matches join the
                end.
              </p>
              <Button
                type="button"
                size="sm"
                disabled={adopting || comparing || adopt.isError}
                focusableWhenDisabled
                onClick={() => {
                  if (
                    cache.isMutating({ mutationKey: comparisonKey, exact: true }) ||
                    cache.isMutating({ mutationKey: adoptionKey, exact: true })
                  )
                    return;
                  adopt.mutate({
                    link: reviewed.candidate.sourceUrl,
                    token: reviewed.pinnedRevisionToken,
                  });
                }}
              >
                {adopting ? 'Adopting checklist…' : 'Adopt reviewed checklist'}
              </Button>
            </>
          )}
        </>
      )}
      <Button
        type="button"
        size="sm"
        variant="link"
        disabled={adopting}
        focusableWhenDisabled
        onClick={close}
      >
        Close comparison
      </Button>
    </section>
  );
}

function RevisionComparison({ review }: { review: Review }) {
  return (
    <>
      <p>
        {review.addedReferences.length} added · {review.absentReferences.length} absent from
        proposed checklist
      </p>
      {review.targetAccountChanged && <p>Target account changed.</p>}
      {review.orderedGroupsChanged && <p>Checklist groups or order changed.</p>}
      {review.addedReferences.length > 0 && (
        <ReferencePages
          label="Added references"
          rows={review.addedReferences.map((reference) => ({ reference }))}
        />
      )}
      {review.absentReferences.length > 0 && (
        <ReferencePages
          label="Absent references"
          rows={review.absentReferences.map((reference) => ({ reference }))}
        />
      )}
      <ReferencePages
        label="Pinned definition"
        account={review.pinned.targetAccount}
        rows={review.pinned.groups.flatMap(({ heading, references }, index) =>
          references.map((reference) => ({ group: index + 1, heading, reference })),
        )}
      />
      <ReferencePages
        label="Proposed definition"
        account={review.candidate.targetAccount}
        rows={review.candidate.groups.flatMap(({ heading, references }, index) =>
          references.map((reference) => ({ group: index + 1, heading, reference })),
        )}
      />
    </>
  );
}

function ReferencePages({
  label,
  account,
  rows,
}: {
  label: string;
  account?: string;
  rows: ReferenceRow[];
}) {
  const [offset, setOffset] = useState(0);
  const end = Math.min(offset + PAGE_SIZE, rows.length);
  return (
    <details>
      <summary>{label}</summary>
      {account && (
        <p>
          For <bdi>{account}</bdi>
        </p>
      )}
      <ol start={offset + 1} aria-label={label}>
        {rows.slice(offset, end).map(({ group, heading, reference }, index) => {
          const previous = rows[offset + index - 1];
          const startsGroup = group !== undefined && (index === 0 || previous?.group !== group);
          const continued = index === 0 && offset > 0 && previous?.group === group;
          return (
            <li key={offset + index}>
              {startsGroup && (
                <span>
                  Group {group}
                  {heading && (
                    <>
                      {' '}
                      · <bdi>{heading}</bdi>
                    </>
                  )}
                  {continued && ' (continued)'}
                </span>
              )}
              {formatChecklistReference(reference)}
            </li>
          );
        })}
      </ol>
      {rows.length > PAGE_SIZE && (
        <LibraryPageNavigation
          label={`${label} pages`}
          first={offset > 0 ? () => setOffset(0) : undefined}
          prev={offset > 0 ? () => setOffset(offset - PAGE_SIZE) : undefined}
          next={end < rows.length ? () => setOffset(end) : undefined}
        />
      )}
    </details>
  );
}
