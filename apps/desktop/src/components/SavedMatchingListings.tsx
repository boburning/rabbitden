import type { RaListingMatch } from '@rabbitden/contracts';
import { skipToken, useQuery } from '@tanstack/react-query';
import { useEffect, useLayoutEffect, useRef, useState } from 'react';

import { Button } from '@/components/ui/button';

import { useApplication } from '../lib/application-context';
import { ApplicationError, errorMessage } from '../lib/errors';
import { formatDate } from '../lib/format';
import { applicationKeys } from '../lib/library-queries';

type Props = {
  systemId: number;
  raHash: string;
  onListingsChanged: () => void;
  focusCheckFile: () => void;
};

function useFocusOnRemoval<Region extends HTMLElement>(focusFallback: () => void) {
  const ref = useRef<Region>(null);
  useLayoutEffect(() => {
    const region = ref.current;
    return () => {
      if (region?.contains(document.activeElement)) focusFallback();
    };
  }, [focusFallback]);
  return ref;
}

export function SavedMatchingListings(props: Props) {
  const [open, setOpen] = useState(false);
  const disclosure = useFocusOnRemoval<HTMLDetailsElement>(props.focusCheckFile);
  return (
    <details
      ref={disclosure}
      className="saved-matching-listings"
      onToggle={(event) => setOpen(event.currentTarget.open)}
    >
      <summary>View saved matching listings</summary>
      {open && <MatchingListingsPage {...props} />}
    </details>
  );
}

function MatchingListingsPage({ systemId, raHash, onListingsChanged, focusCheckFile }: Props) {
  const { client, data } = useApplication();
  const read = client.readSavedMatchingListings;
  const [position, setPosition] = useState<{ cursor: string | null; number: number }>({
    cursor: null,
    number: 1,
  });
  const feedback = useRef<HTMLParagraphElement>(null);
  const page = useQuery({
    queryKey: [
      ...applicationKeys.raChecks(client.id),
      'matching-listings',
      systemId,
      raHash,
      data.overview.revision,
      position.cursor,
    ],
    queryFn: read ? () => read(systemId, raHash, position.cursor) : skipToken,
    gcTime: 0,
    networkMode: 'always',
    retry: false,
  });
  const expired = page.error instanceof ApplicationError && page.error.code === 'library_changed';
  const changed =
    position.cursor === null && page.data?.nextCursor === null && page.data.listings.length < 2;
  const listings = expired || changed ? [] : (page.data?.listings ?? []);
  const next = page.isSuccess ? page.data.nextCursor : null;

  useEffect(() => {
    if (changed) onListingsChanged();
  }, [changed, onListingsChanged]);

  function firstPage() {
    feedback.current?.focus();
    if (position.cursor) setPosition({ cursor: null, number: 1 });
    else {
      if (changed) onListingsChanged();
      void page.refetch();
    }
  }

  function nextPage() {
    if (!next) return;
    feedback.current?.focus();
    setPosition({ cursor: next, number: position.number + 1 });
  }

  return (
    <>
      <p ref={feedback} role="status" tabIndex={-1}>
        {page.isPending
          ? 'Loading saved listings…'
          : changed
            ? 'The saved match changed.'
            : listings.length > 0 && `Page ${position.number}`}
      </p>
      {page.isError && (
        <p role="alert">
          {expired
            ? 'The library changed. Start again from the first page.'
            : errorMessage(page.error)}
        </p>
      )}
      {listings.length > 0 && (
        <ul aria-label="Saved matching listings">
          {listings.map((listing) => (
            <MatchingListingRow
              key={listing.pageGameId}
              listing={listing}
              focusCheckFile={focusCheckFile}
            />
          ))}
        </ul>
      )}
      {(changed || page.isError || position.cursor || next) && (
        <MatchingPageControls
          reload={changed || (page.isError && !position.cursor)}
          firstDisabled={page.isFetching || (!position.cursor && !page.isError && !changed)}
          nextDisabled={page.isFetching || !next}
          onFirstPage={firstPage}
          onNextPage={nextPage}
          focusCheckFile={focusCheckFile}
        />
      )}
    </>
  );
}

function MatchingPageControls({
  reload,
  firstDisabled,
  nextDisabled,
  onFirstPage,
  onNextPage,
  focusCheckFile,
}: {
  reload: boolean;
  firstDisabled: boolean;
  nextDisabled: boolean;
  onFirstPage: () => void;
  onNextPage: () => void;
  focusCheckFile: () => void;
}) {
  const controls = useFocusOnRemoval<HTMLElement>(focusCheckFile);
  return (
    <nav ref={controls} className="page-controls" aria-label="Matching listing pages">
      <Button
        variant="secondary"
        size="sm"
        disabled={firstDisabled}
        focusableWhenDisabled
        onClick={onFirstPage}
      >
        {reload ? 'Reload saved listings' : 'First page'}
      </Button>
      <Button
        variant="secondary"
        size="sm"
        disabled={nextDisabled}
        focusableWhenDisabled
        onClick={onNextPage}
      >
        Next page
      </Button>
    </nav>
  );
}

function MatchingListingRow({
  listing,
  focusCheckFile,
}: {
  listing: RaListingMatch;
  focusCheckFile: () => void;
}) {
  const row = useFocusOnRemoval<HTMLLIElement>(focusCheckFile);
  return (
    <li ref={row} className="ra-source">
      <strong>{listing.title}</strong>
      <p>
        RetroAchievements page {listing.pageGameId}
        {' · '}
        Captured <time dateTime={listing.capturedAt}>{formatDate(listing.capturedAt)}</time>
      </p>
      {listing.labels.length > 0 && <p>{listing.labels.join(', ')}</p>}
      <details>
        <summary>Capture source</summary>
        <p>
          <code>{listing.sourceUrl}</code>
        </p>
        <p>
          Capture SHA-256 <code>{listing.captureSha256}</code>
        </p>
      </details>
    </li>
  );
}
