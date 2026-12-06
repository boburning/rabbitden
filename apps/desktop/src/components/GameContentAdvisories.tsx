import { useId, useRef, useState } from 'react';

import { Button } from '@/components/ui/button';

import { errorMessage } from '../lib/errors';
import { formatDate } from '../lib/format';
import type { RaContentAdvisoriesClient } from '../lib/library-queries';
import { CachedGameIcon } from './CachedGameIcon';
import { CopyText } from './CopyText';

type Evidence = Awaited<ReturnType<RaContentAdvisoriesClient['read']>>;
type ArtworkEvidence = Awaited<ReturnType<RaContentAdvisoriesClient['readArtwork']>>;

const advisoryLabels = {
  mature_content: 'Mature Content',
  photosensitive_epilepsy_warning: 'Photosensitive Epilepsy Warning',
};

export function GameContentAdvisories({
  gameId,
  setId,
  evidence,
  artwork,
  opening,
  error,
  reload,
}: {
  gameId: number;
  setId: number | undefined;
  evidence: Evidence | undefined;
  artwork: ArtworkEvidence | undefined;
  opening: boolean;
  error: Error | null;
  reload: () => void;
}) {
  const id = useId();
  const heading = useRef<HTMLHeadingElement>(null);
  const otherArtworkNotices = artwork?.filter(
    ({ notice }) =>
      !evidence?.advisories?.some(
        (viewed) => viewed.kind === notice.kind && viewed.gameId === notice.gameId,
      ),
  );

  return (
    <section className="ra-content-advisories" aria-labelledby={id}>
      <h3 id={id} ref={heading} tabIndex={-1}>
        Content advisories
      </h3>
      {opening && <p role="status">Checking saved advisories…</p>}
      {error && (
        <>
          <p role="status">Couldn’t read saved advisories. {errorMessage(error)}</p>
          <Button
            size="sm"
            type="button"
            variant="secondary"
            onClick={(event) => {
              if (event.currentTarget === document.activeElement) {
                heading.current?.focus({ preventScroll: true });
              }
              reload();
            }}
          >
            Retry advisories
          </Button>
        </>
      )}
      {evidence?.advisories ? (
        <>
          <p>
            Set {setId}
            {evidence.backingGameId !== null && ` · Backing game ${evidence.backingGameId}`} · Saved
            on <time dateTime={evidence.capturedAt}>{formatDate(evidence.capturedAt)}</time>
          </p>
          <ul>
            {evidence.advisories.map((notice) => (
              <li key={notice.kind}>
                {advisoryLabels[notice.kind]} · Game {notice.gameId}
              </li>
            ))}
          </ul>
        </>
      ) : (
        !opening && <p>Saved advisory information is unavailable.</p>
      )}
      {!!otherArtworkNotices?.length && (
        <>
          <p>Saved advisories for this game’s artwork</p>
          <ul>
            {otherArtworkNotices.map(({ notice, sourceGameId, setId: sourceSet, capturedAt }) => (
              <li key={notice.kind}>
                {advisoryLabels[notice.kind]} · Game {notice.gameId} · Set {sourceSet} ·{' '}
                {sourceGameId !== gameId && `Source game ${sourceGameId} · `}
                <time dateTime={capturedAt}>{formatDate(capturedAt)}</time>
              </li>
            ))}
          </ul>
        </>
      )}
      {!opening && <OfficialGameDestination gameId={gameId} setId={setId} />}
    </section>
  );
}

export function OfficialGameDestination({
  gameId,
  setId,
}: {
  gameId: number;
  setId: number | undefined;
}) {
  const destination = `https://retroachievements.org/game/${gameId}${setId === undefined ? '' : `?set=${setId}`}`;
  return (
    <div className="ra-official-game-destination">
      <span>Official RetroAchievements game page</span> <code>{destination}</code>{' '}
      <CopyText value={destination} label="official game link" />
    </div>
  );
}

export function GameAdvisoryArtwork({
  source,
  guarded,
}: {
  source: string | undefined;
  guarded: boolean;
}) {
  const [revealed, setRevealed] = useState(false);
  const image = useId();

  return (
    <>
      <span id={image} className="ra-game-title-icon">
        <CachedGameIcon key={source} src={guarded && !revealed ? undefined : source} />
      </span>
      {guarded && source && (
        <Button
          className="ra-game-title-reveal"
          size="sm"
          type="button"
          variant="secondary"
          aria-controls={image}
          aria-expanded={revealed}
          onClick={() => setRevealed(!revealed)}
        >
          {revealed ? 'Hide artwork' : 'Reveal artwork'}
        </Button>
      )}
    </>
  );
}
