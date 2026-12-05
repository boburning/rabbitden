import { useState } from 'react';

import { Button } from '@/components/ui/button';

import { errorMessage } from '../lib/errors';
import { formatDate } from '../lib/format';
import {
  useSavedAchievementDates,
  type SavedAchievementDatesRequest,
} from '../lib/library-queries';

export function SavedAchievementDates(request: SavedAchievementDatesRequest) {
  const [open, setOpen] = useState(false);
  return (
    <details
      className="ra-achievement-dates"
      onToggle={(event) => setOpen(event.currentTarget.open)}
    >
      <summary>Saved achievement dates</summary>
      {open && (
        <AchievementDatesPage
          key={JSON.stringify([request.gameId, request.accountUlid, request.captureKey])}
          {...request}
        />
      )}
    </details>
  );
}

function AchievementDatesPage(request: SavedAchievementDatesRequest) {
  const [cursor, setCursor] = useState<string | null>(null);
  const result = useSavedAchievementDates(request, cursor);
  const record = result.data;
  const captured = record?.state === 'captured' ? record : null;
  const next = captured?.nextCursor ?? null;
  const retry = result.isError;

  return (
    <div className="ra-achievement-date-page">
      <div role="status">
        {result.isFetching && <p>Opening saved achievement dates…</p>}
        {record?.state === 'snapshot_unavailable' && (
          <p>No achievement dates are available for this saved progress.</p>
        )}
        {record?.state === 'snapshot_changed' && (
          <p>The saved capture changed. Open the first page again.</p>
        )}
        {captured?.entries.length === 0 && <p>This capture lists no achievements.</p>}
        {captured && (
          <p>
            Captured{' '}
            <time dateTime={captured.source.fetchedAt}>
              {formatDate(captured.source.fetchedAt)}
            </time>
          </p>
        )}
      </div>
      {retry && (
        <p role="alert">Couldn’t read saved achievement dates. {errorMessage(result.error)}</p>
      )}
      {captured && captured.entries.length > 0 && (
        <table className="ra-achievement-dates-table">
          <caption className="sr-only">Saved dates by achievement</caption>
          <thead>
            <tr>
              <th scope="col">Achievement</th>
              <th scope="col">Earned</th>
              <th scope="col">Hardcore</th>
            </tr>
          </thead>
          <tbody>
            {captured.entries.map((entry) => (
              <tr key={entry.achievementId}>
                <th scope="row">{entry.achievementId}</th>
                <td>
                  <EarnedDate value={entry.earnedAt} />
                </td>
                <td>
                  <EarnedDate value={entry.hardcoreEarnedAt} />
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
      <div className="ra-check-actions" role="group" aria-label="Achievement date pages">
        <Button
          type="button"
          size="sm"
          variant="secondary"
          disabled={result.isFetching || cursor === null}
          focusableWhenDisabled
          onClick={() => setCursor(null)}
        >
          First page
        </Button>
        <Button
          type="button"
          size="sm"
          variant="secondary"
          disabled={result.isFetching || (!retry && next === null)}
          focusableWhenDisabled
          onClick={() => (retry ? void result.refetch() : setCursor(next))}
        >
          {retry ? 'Retry dates' : 'Next page'}
        </Button>
      </div>
    </div>
  );
}

function EarnedDate({ value }: { value: string | null }) {
  return value ? <time dateTime={value.replace(' ', 'T')}>{value}</time> : 'No date reported';
}
