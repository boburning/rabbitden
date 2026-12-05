import { skipToken, useQuery } from '@tanstack/react-query';
import { Link, useNavigate, useParams, useSearch } from '@tanstack/react-router';
import { useId, useRef } from 'react';

import { Button } from '@/components/ui/button';

import { GameAchievementSets } from '../components/GameAchievementSets';
import { RetroAchievementsProgress } from '../components/RetroAchievementsProgress';
import { useApplication } from '../lib/application-context';
import { errorMessage } from '../lib/errors';
import { formatDate } from '../lib/format';
import { applicationKeys, capabilitiesQueryOptions } from '../lib/library-queries';

export function GameAchievementsScreen() {
  const params = useParams({ from: '/game/$gameId' });
  const { set } = useSearch({ from: '/game/$gameId' });
  const navigate = useNavigate({ from: '/game/$gameId' });
  const id = /^[1-9]\d{0,9}$/.test(params.gameId) ? Number(params.gameId) : 0;
  const gameId = id > 0 && id <= 4294967295 ? id : null;
  const { client, data: library } = useApplication();
  const service = client.retroAchievements;
  const capabilities = useQuery(capabilitiesQueryOptions(client));
  const heading = useRef<HTMLHeadingElement>(null);
  const achievementsHeading = useId();
  const index = useQuery({
    queryKey: [...applicationKeys.raChecks(client.id), 'indexed-game', gameId],
    queryFn: gameId !== null && service ? () => service.readIndexedGame(gameId) : skipToken,
    gcTime: 0,
    networkMode: 'always',
    retry: false,
  });
  const game = index.data;

  return (
    <div className="ra-game-workspace">
      <header className="page-heading">
        <div>
          <h1 ref={heading} tabIndex={-1}>
            {game?.title ?? 'Game achievements'}
          </h1>
          {gameId !== null && <p>RetroAchievements game {gameId}</p>}
        </div>
      </header>
      {gameId === null ? (
        <p>Open a game using its RetroAchievements game ID.</p>
      ) : !service ? (
        <p>Open the desktop app to read its saved game index.</p>
      ) : index.isPending ? (
        <p role="status">Opening the saved game…</p>
      ) : index.isSuccess && game === null ? (
        <p>This game is unavailable in the saved index.</p>
      ) : null}
      {index.isError && (
        <div className="ra-game-recovery">
          <p role="alert">
            {game
              ? 'Couldn’t reload the game. Showing the saved entry. '
              : 'Couldn’t open the saved game. '}
            {errorMessage(index.error)}
          </p>
          <Button
            type="button"
            variant="secondary"
            onClick={() => {
              heading.current?.focus({ preventScroll: true });
              void index.refetch();
            }}
          >
            Retry saved game
          </Button>
        </div>
      )}
      {game && service && (
        <>
          <h2 id={achievementsHeading}>Achievements</h2>
          <GameAchievementSets
            key={game.gameId}
            gameId={game.gameId}
            clientId={client.id}
            service={client.retroAchievementsSets}
            revision={library.overview.revision}
            requestedSet={set}
            onViewSet={(setId) =>
              void navigate({
                search: setId === undefined ? {} : { set: setId },
                resetScroll: false,
              })
            }
          >
            <RetroAchievementsProgress
              gameId={game.gameId}
              clientId={client.id}
              service={service}
              canManageKey={capabilities.data?.raWebApiCredentials === true}
              labelledBy={achievementsHeading}
              achievementsInline
            />
          </GameAchievementSets>
          <details className="ra-game-index-details">
            <summary>Game index details</summary>
            <p>{game.publishedAchievements} published achievements in the saved index.</p>
            <p>
              {game.sourceKind === 'web_api' ? 'Web API response' : 'Offline capture'} ·{' '}
              <time dateTime={game.capturedAt}>{formatDate(game.capturedAt)}</time>
            </p>
          </details>
        </>
      )}
      <Link to="/library" search={{}} className="button secondary">
        Open Library
      </Link>
    </div>
  );
}
