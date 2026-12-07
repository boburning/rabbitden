import { skipToken, useQuery } from '@tanstack/react-query';
import { useRef, useState } from 'react';

import { Button } from '@/components/ui/button';

import { useApplication } from '../lib/application-context';
import { ApplicationError, errorMessage } from '../lib/errors';
import { formatDate } from '../lib/format';
import { applicationKeys } from '../lib/library-queries';

type Props = { systemId: number; raHash: string };

export function SavedMatchingListings(props: Props) {
  const [open, setOpen] = useState(false);
  return (
    <details
      className="saved-matching-listings"
      onToggle={(event) => setOpen(event.currentTarget.open)}
    >
      <summary>View saved matching listings</summary>
      {open && <MatchingListingsPage {...props} />}
    </details>
  );
}

function MatchingListingsPage({ systemId, raHash }: Props) {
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
  const listings = page.isSuccess ? page.data.listings : [];
  const next = page.isSuccess ? page.data.nextCursor : null;
  const expired = page.error instanceof ApplicationError && page.error.code === 'library_changed';

  function firstPage() {
    feedback.current?.focus();
    if (position.cursor) setPosition({ cursor: null, number: 1 });
    else void page.refetch();
  }

  return (
    <>
      <p ref={feedback} role="status" tabIndex={-1}>
        {page.isPending
          ? 'Loading saved listings…'
          : page.isSuccess &&
            (listings.length > 0
              ? `Page ${position.number}`
              : 'No saved listings match this hash.')}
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
            <li key={listing.pageGameId} className="ra-source">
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
          ))}
        </ul>
      )}
      {(page.isError || position.cursor || next) && (
        <nav className="page-controls" aria-label="Matching listing pages">
          <Button
            variant="secondary"
            size="sm"
            disabled={page.isFetching || (!position.cursor && !page.isError)}
            focusableWhenDisabled
            onClick={firstPage}
          >
            {page.isError && !position.cursor ? 'Reload saved listings' : 'First page'}
          </Button>
          <Button
            variant="secondary"
            size="sm"
            disabled={page.isFetching || !next}
            focusableWhenDisabled
            onClick={() => {
              if (next) {
                feedback.current?.focus();
                setPosition({ cursor: next, number: position.number + 1 });
              }
            }}
          >
            Next page
          </Button>
        </nav>
      )}
    </>
  );
}
