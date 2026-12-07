import { useIsMutating, useMutation, useQueryClient } from '@tanstack/react-query';
import { useId, useRef, useState } from 'react';

import { errorMessage } from '../lib/errors';
import { plural } from '../lib/format';
import type { SavedPublicHashPageClient } from '../lib/library-queries';
import { Button } from './ui/button';
import { Input } from './ui/input';

type HashPageReview = NonNullable<
  Awaited<ReturnType<SavedPublicHashPageClient['review']>>
>['listing'];
type SupportedHash = HashPageReview['added'][number];
const rowsPerPage = 20;

export function SavedHashPageImport({
  clientId,
  hashPage,
  onImported,
}: {
  clientId: string;
  hashPage: SavedPublicHashPageClient;
  onImported: () => Promise<void>;
}) {
  const formLabel = useId();
  const timeLabel = useId();
  const choose = useRef<HTMLButtonElement>(null);
  const cache = useQueryClient();
  const [time, setTime] = useState('');
  const mutationKey = ['import-public-capture', clientId] as const;
  const pending = useIsMutating({ mutationKey, exact: true }) > 0;
  const review = useMutation({
    mutationKey,
    mutationFn: hashPage.review,
    networkMode: 'always',
    retry: false,
  });
  const publish = useMutation({
    mutationKey,
    mutationFn: hashPage.import,
    networkMode: 'always',
    retry: false,
    onSuccess: onImported,
  });
  const staged = review.data;
  const failure = review.error ?? publish.error;

  return (
    <details className="catalog-import">
      <summary id={formLabel}>Import saved supported hashes</summary>
      <form
        aria-labelledby={formLabel}
        onSubmit={(event) => {
          event.preventDefault();
          if (!time || cache.isMutating({ mutationKey, exact: true })) return;
          publish.reset();
          review.mutate(time.length === 16 ? `${time}:00Z` : `${time}Z`);
        }}
      >
        <p>Choose the complete Supported Game Hashes HTML page saved while signed out.</p>
        <div className="catalog-field">
          <label htmlFor={timeLabel}>Hash page capture date and time (UTC)</label>
          <Input
            id={timeLabel}
            type="datetime-local"
            value={time}
            required
            disabled={pending}
            onChange={(event) => {
              setTime(event.currentTarget.value);
              review.reset();
              publish.reset();
            }}
          />
        </div>
        <Button
          ref={choose}
          type="submit"
          variant="secondary"
          disabled={pending}
          focusableWhenDisabled
        >
          Choose hash page to review
        </Button>
        {staged && (
          <HashPageReview key={staged.listing.candidate.captureSha256} listing={staged.listing} />
        )}
        {staged?.listing.wouldUpdate && (
          <Button
            type="button"
            disabled={pending}
            focusableWhenDisabled
            onClick={() => {
              if (cache.isMutating({ mutationKey, exact: true })) return;
              choose.current?.focus({ preventScroll: true });
              review.reset();
              publish.mutate(staged.request);
            }}
          >
            Import reviewed hashes
          </Button>
        )}
        <div role="status">
          {review.isPending && <p>Waiting for selection or checking the saved hash page…</p>}
          {staged && <p>Hash page review ready.</p>}
          {publish.isPending && <p>Checking and importing the reviewed hash page…</p>}
          {publish.data && (
            <p>
              {publish.data.updated
                ? `Imported supported hashes for RA game ${publish.data.pageGameId}.`
                : `Supported hashes for RA game ${publish.data.pageGameId} are already saved.`}
            </p>
          )}
        </div>
        {failure && (
          <p className="recovery-error" role="alert">
            {errorMessage(failure)}
          </p>
        )}
      </form>
    </details>
  );
}

function HashPageReview({ listing }: { listing: HashPageReview }) {
  const [visibleRows, setVisibleRows] = useState(rowsPerPage);
  const { added, removed, changed, candidate, previous, rawCopyMatches } = listing;
  const rows = [
    ...added.map((hash) => ({ before: null, after: hash })),
    ...removed.map((hash) => ({ before: hash, after: null })),
    ...changed,
  ];

  return (
    <div className="saved-hash-review">
      <h2>{candidate.title}</h2>
      <p>
        RA game {listing.pageGameId} · System {listing.systemId}
      </p>
      <p>
        {plural(candidate.hashCount, 'supported hash', 'supported hashes')} captured{' '}
        <CaptureTime value={candidate.capturedAt} />.
      </p>
      {previous ? (
        <p>
          Saved listing
          {previous.title !== candidate.title && (
            <>
              {' '}
              for <strong>{previous.title}</strong>
            </>
          )}{' '}
          has {plural(previous.hashCount, 'supported hash', 'supported hashes')} from{' '}
          <CaptureTime value={previous.capturedAt} />.
        </p>
      ) : (
        <p>There is no saved listing for this game.</p>
      )}
      {rawCopyMatches.state === 'system_unavailable' ? (
        <p>This system’s hash listings cannot be imported in RAbbitDen yet.</p>
      ) : !listing.wouldUpdate ? (
        <p>This listing is already saved.</p>
      ) : rows.length === 0 ? (
        <p>
          {!previous
            ? 'This page lists no supported hashes.'
            : previous.title !== candidate.title
              ? 'The game title changed. The supported hashes are unchanged.'
              : 'Only the capture details changed.'}
        </p>
      ) : (
        <p>
          {added.length} added · {removed.length} removed · {changed.length} changed
        </p>
      )}
      {rawCopyMatches.state === 'workspace_unavailable' && (
        <p>No workspace was available to check for matching saved raw copies.</p>
      )}
      {rows.length > 0 && (
        <details>
          <summary>View changed hashes</summary>
          <ul>
            {rows.slice(0, visibleRows).map(({ before, after }) => {
              const hash = after?.raHash ?? before?.raHash ?? '';
              const count =
                rawCopyMatches.state === 'available'
                  ? rawCopyMatches.countsByHash[hash]
                  : undefined;
              return (
                <li key={hash}>
                  <strong>{before && after ? 'Changed' : after ? 'Added' : 'Removed'}</strong>{' '}
                  <code>{hash}</code>
                  {before && <HashDetails label="Saved" row={before} />}
                  {after && <HashDetails label="Incoming" row={after} />}
                  {count !== undefined && (
                    <p>{plural(count, 'matching saved raw copy', 'matching saved raw copies')}</p>
                  )}
                </li>
              );
            })}
          </ul>
          {visibleRows < rows.length && (
            <Button
              type="button"
              variant="secondary"
              onClick={() => setVisibleRows(visibleRows + rowsPerPage)}
            >
              Show more changed hashes
            </Button>
          )}
        </details>
      )}
    </div>
  );
}

function HashDetails({ label, row }: { label: string; row: SupportedHash }) {
  const description = row.labels.length ? row.labels.join(', ') : 'No labels';
  return (
    <p>
      {label} · {description} · {row.patchUrl ? <code>{row.patchUrl}</code> : 'No patch link'}
    </p>
  );
}

const captureTimeFormat = new Intl.DateTimeFormat(undefined, {
  year: 'numeric',
  month: 'short',
  day: 'numeric',
  hour: 'numeric',
  minute: 'numeric',
  timeZone: 'UTC',
  timeZoneName: 'short',
});

function CaptureTime({ value }: { value: string }) {
  const date = new Date(value);
  return (
    <time dateTime={value}>
      {Number.isNaN(date.valueOf()) ? value : captureTimeFormat.format(date)}
    </time>
  );
}
