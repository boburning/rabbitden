import { useCallback, useId, useRef, type ReactNode } from 'react';

import { Button } from '@/components/ui/button';
import { NativeSelect } from '@/components/ui/native-select';

import { publicId } from '../lib/discover-search';
import { errorMessage } from '../lib/errors';
import { formatDate, plural, raSetKindLabels } from '../lib/format';
import type { useGameAchievementSets } from '../lib/library-queries';

export function GameAchievementSets({
  view,
  onViewSet,
  renderWorkingOn,
  advisories,
  progress,
  children,
}: {
  view: ReturnType<typeof useGameAchievementSets>;
  onViewSet: (setId: number | undefined) => void;
  renderWorkingOn?: (setId: number) => ReactNode;
  advisories: ReactNode;
  progress: ReactNode;
  children: ReactNode;
}) {
  const { result, catalog, sets, additionalSet, viewedSet, openingSet, fallback, canReadSets } =
    view;
  const selectId = useId();
  const selector = useRef<HTMLSelectElement>(null);
  const baseView = useRef<HTMLDivElement | null>(null);
  const setBaseView = useCallback((node: HTMLDivElement | null) => {
    if (
      !node &&
      baseView.current?.contains(document.activeElement) &&
      selector.current?.isConnected
    ) {
      selector.current.focus();
    }
    baseView.current = node;
  }, []);
  return (
    <>
      {canReadSets && (
        <div className="ra-game-set-choice">
          <label htmlFor={selectId}>View set</label>
          <NativeSelect
            id={selectId}
            ref={selector}
            value={openingSet ? 'loading' : (additionalSet?.setId ?? '')}
            onChange={(event) => onViewSet(publicId(event.currentTarget.value))}
          >
            {openingSet && (
              <option value="loading" disabled>
                Opening saved sets…
              </option>
            )}
            <option value="">Base</option>
            {sets
              ?.filter((set) => set.kind !== 'base')
              .map((set) => (
                <option key={set.setId} value={set.setId}>
                  Set {set.setId} · {set.title ?? raSetKindLabels[set.kind]}
                </option>
              ))}
          </NativeSelect>
        </div>
      )}
      {result.isError ? (
        <div className="ra-game-recovery">
          <p role="status">
            Couldn’t read saved sets. {catalog && 'Showing the last saved sets. '}
            {fallback && 'Showing Base. '}
            {errorMessage(result.error)}
          </p>
          <Button
            type="button"
            variant="secondary"
            onClick={() => {
              selector.current?.focus({ preventScroll: true });
              void result.refetch();
            }}
          >
            Reload saved sets
          </Button>
        </div>
      ) : fallback ? (
        <p role="status">This set is unavailable in the saved catalog. Showing Base.</p>
      ) : null}
      {advisories}
      {additionalSet && catalog && (
        <div key={additionalSet.setId} className="ra-game-set-summary">
          <h3>{additionalSet.title ?? raSetKindLabels[additionalSet.kind]}</h3>
          <p>
            {raSetKindLabels[additionalSet.kind]} ·{' '}
            {plural(additionalSet.publishedAchievements, 'published achievement')}
          </p>
          <p>
            {catalog.sourceKind === 'web_api' ? 'Fetched' : 'Imported capture'}{' '}
            <time dateTime={catalog.capturedAt}>{formatDate(catalog.capturedAt)}</time>
          </p>
          <p>The saved achievement list for this set is unavailable.</p>
        </div>
      )}
      {progress}
      {!additionalSet && !openingSet && (
        <div key="base" ref={setBaseView}>
          {children}
        </div>
      )}
      {!openingSet && viewedSet && renderWorkingOn?.(viewedSet.setId)}
    </>
  );
}
