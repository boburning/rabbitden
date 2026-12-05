import { useState } from 'react';

import { Button } from '@/components/ui/button';

import { errorMessage } from '../lib/errors';
import { formatDate } from '../lib/format';
import {
  useSavedAchievementDates,
  type SavedAchievementDatesRequest,
  type SavedAchievementFilter,
} from '../lib/library-queries';

const achievementTypes = {
  progression: 'Progression',
  win_condition: 'Win Condition',
  missable: 'Missable',
  no_type: 'No type',
} as const;

export type SavedAchievementView = {
  filter: SavedAchievementFilter;
  onFilterChange: (filter: SavedAchievementFilter) => void;
};

type SavedAchievementDatesProps = SavedAchievementDatesRequest & {
  view: SavedAchievementView | undefined;
  reloadingProgress: boolean;
  reloadProgress: () => Promise<unknown>;
};

export function SavedAchievementDates(request: SavedAchievementDatesProps) {
  const [open, setOpen] = useState(false);
  const { view } = request;
  const filter = view?.filter ?? 'all';
  const page = (view || open) && (
    <AchievementDatesPage
      key={JSON.stringify([request.gameId, request.accountUlid, filter])}
      {...request}
      filter={filter}
    />
  );
  if (view) {
    return (
      <>
        <label className="ra-achievement-filter">
          <input
            type="checkbox"
            checked={filter === 'casual_to_hardcore'}
            onChange={(event) =>
              view.onFilterChange(event.currentTarget.checked ? 'casual_to_hardcore' : 'all')
            }
          />
          Casual to Hardcore
        </label>
        {page}
      </>
    );
  }
  return (
    <details
      className="ra-achievement-dates"
      onToggle={(event) => setOpen(event.currentTarget.open)}
    >
      <summary>Saved achievements</summary>
      {page}
    </details>
  );
}

function AchievementDatesPage(
  request: SavedAchievementDatesProps & { filter: SavedAchievementFilter },
) {
  const { capture, view, filter, reloadProgress, reloadingProgress } = request;
  const captureKey = JSON.stringify([capture.sourceUrl, capture.fetchedAt, capture.responseSha256]);
  const [page, setPage] = useState<{ captureKey: string; cursors: readonly string[] } | null>(null);
  const casualToHardcore = filter === 'casual_to_hardcore';
  const cursors = page?.captureKey === captureKey ? page.cursors : [];
  const cursor = cursors.at(-1) ?? null;
  const result = useSavedAchievementDates(request, cursor, filter);
  const record = result.data;
  const saved = record?.state === 'captured' ? record : null;
  const changed =
    record?.state === 'snapshot_changed' ||
    (!!saved &&
      (saved.source.sourceUrl !== capture.sourceUrl ||
        saved.source.fetchedAt !== capture.fetchedAt ||
        saved.source.responseSha256 !== capture.responseSha256));
  const captured = changed ? null : saved;
  const next = captured?.nextCursor ?? null;
  const retry = result.isError;

  return (
    <div className="ra-achievement-date-page">
      <div role="status">
        {result.isFetching && <p>Opening saved achievements…</p>}
        {record?.state === 'snapshot_unavailable' && (
          <p>No saved achievement details are available.</p>
        )}
        {changed && (
          <p>The saved capture changed. Reload saved achievements to see its first page.</p>
        )}
        {captured?.entries.length === 0 && (
          <p>
            {casualToHardcore
              ? 'This capture lists no Casual unlocks without a Hardcore date.'
              : 'This capture lists no achievements.'}
          </p>
        )}
        {captured && !view && (
          <p>
            Captured{' '}
            <time dateTime={captured.source.fetchedAt}>
              {formatDate(captured.source.fetchedAt)}
            </time>
          </p>
        )}
      </div>
      {retry && <p role="alert">Couldn’t read saved achievements. {errorMessage(result.error)}</p>}
      {captured && captured.entries.length > 0 && (
        <table className="ra-achievement-dates-table">
          <caption className="sr-only">Saved achievements and earned dates</caption>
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
                <th scope="row">
                  {entry.title ?? `Achievement ${entry.achievementId}`}
                  <span className="ra-achievement-row-details">
                    {entry.title && `#${entry.achievementId} · `}
                    {entry.achievementType
                      ? achievementTypes[entry.achievementType]
                      : 'Type unavailable'}
                  </span>
                </th>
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
      <div className="ra-check-actions" role="group" aria-label="Achievement pages">
        <Button
          type="button"
          size="sm"
          variant="secondary"
          disabled={result.isFetching || reloadingProgress || (cursor === null && !changed)}
          focusableWhenDisabled
          onClick={() => {
            setPage(null);
            if (changed) void reloadProgress();
          }}
        >
          {changed ? 'Reload saved achievements' : 'First page'}
        </Button>
        <Button
          type="button"
          size="sm"
          variant="secondary"
          disabled={result.isFetching || reloadingProgress || changed || cursor === null}
          focusableWhenDisabled
          onClick={() => setPage({ captureKey, cursors: cursors.slice(0, -1) })}
        >
          Previous page
        </Button>
        <Button
          type="button"
          size="sm"
          variant="secondary"
          disabled={result.isFetching || reloadingProgress || (!retry && next === null)}
          focusableWhenDisabled
          onClick={() => {
            if (retry) void result.refetch();
            else if (next) setPage({ captureKey, cursors: [...cursors, next] });
          }}
        >
          {retry ? 'Retry achievements' : 'Next page'}
        </Button>
      </div>
    </div>
  );
}

function EarnedDate({ value }: { value: string | null }) {
  return value ? <time dateTime={value.replace(' ', 'T')}>{value}</time> : 'No date reported';
}
