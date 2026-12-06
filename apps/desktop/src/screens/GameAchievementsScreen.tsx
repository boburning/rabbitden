import { skipToken, useQuery } from '@tanstack/react-query';
import { Link, useLocation, useNavigate, useParams, useSearch } from '@tanstack/react-router';
import { useId, useRef } from 'react';

import { Button } from '@/components/ui/button';

import { CachedGameIcon } from '../components/CachedGameIcon';
import { GameAchievementSets } from '../components/GameAchievementSets';
import { GameFinishGoal } from '../components/GameFinishGoal';
import { GameLibraryMembership } from '../components/GameLibraryMembership';
import { GameRetroArchPlay } from '../components/GameRetroArchPlay';
import { GameWorkingOn } from '../components/GameWorkingOn';
import { LaunchModeSetting } from '../components/LaunchModeSetting';
import { RetroAchievementsProgress } from '../components/RetroAchievementsProgress';
import { useApplication } from '../lib/application-context';
import { errorMessage } from '../lib/errors';
import { formatDate } from '../lib/format';
import {
  applicationKeys,
  capabilitiesQueryOptions,
  retroArchPlayProfile,
} from '../lib/library-queries';

export function GameAchievementsScreen() {
  const params = useParams({ from: '/game/$gameId' });
  const { set, achievementFilter } = useSearch({ from: '/game/$gameId' });
  const selectedCopy = useLocation({ select: (location) => location.state.gamePlayCopy });
  const navigate = useNavigate({ from: '/game/$gameId' });
  const id = /^[1-9]\d{0,9}$/.test(params.gameId) ? Number(params.gameId) : 0;
  const gameId = id > 0 && id <= 4294967295 ? id : null;
  const { client, data: library } = useApplication();
  const service = client.retroAchievements;
  const capabilities = useQuery(capabilitiesQueryOptions(client));
  const heading = useRef<HTMLHeadingElement>(null);
  const achievementsHeading = useId();
  const achievements = useRef<HTMLHeadingElement>(null);
  const result = useQuery({
    queryKey: applicationKeys.raSavedGame(client.id, gameId),
    queryFn: gameId !== null && service ? () => service.readSavedGame(gameId) : skipToken,
    gcTime: 0,
    networkMode: 'always',
    retry: false,
  });
  const game = result.data;
  const iconSource =
    game && game.gameId === gameId && library.canScan
      ? client.cachedGamePageIconUrl?.(game.gameId)
      : undefined;
  const indexed = game?.source.kind === 'game_index' ? game.source : null;
  const playCapabilities = capabilities.data;
  const workingOn = capabilities.data?.localInventory ? client.raWorkingOn : null;
  const profiles = client.retroAchievementsProfiles;
  const canPlay =
    retroArchPlayProfile(playCapabilities, 'game_boy') ||
    retroArchPlayProfile(playCapabilities, 'nes_famicom') ||
    retroArchPlayProfile(playCapabilities, 'game_boy', true);

  function showSet(setId: number | undefined, browseAll = false) {
    return navigate({
      search: (current) => {
        const next = { ...current };
        if (setId === undefined) delete next.set;
        else next.set = setId;
        if (browseAll) delete next.achievementFilter;
        return next;
      },
      state: true,
      resetScroll: false,
    });
  }

  return (
    <div className="ra-game-workspace">
      <header className="page-heading">
        <div className="ra-game-title">
          {gameId !== null && (
            <CachedGameIcon key={`${gameId}:${iconSource ?? ''}`} src={iconSource} />
          )}
          <div>
            <h1 ref={heading} tabIndex={-1}>
              {game?.title ?? 'Game achievements'}
            </h1>
            {gameId !== null && <p>RetroAchievements game {gameId}</p>}
          </div>
        </div>
      </header>
      {gameId === null ? (
        <p>Open a game using its RetroAchievements game ID.</p>
      ) : !service ? (
        <p>Open the desktop app to read its saved games.</p>
      ) : result.isPending ? (
        <p role="status">Opening the saved game…</p>
      ) : result.isSuccess && game === null ? (
        <p>No saved game matches this ID.</p>
      ) : null}
      {result.isError && (
        <div className="ra-game-recovery">
          <p role="alert">
            {game
              ? 'Couldn’t reload the game. Showing the saved entry. '
              : 'Couldn’t open the saved game. '}
            {errorMessage(result.error)}
          </p>
          <Button
            type="button"
            variant="secondary"
            onClick={() => {
              heading.current?.focus({ preventScroll: true });
              void result.refetch();
            }}
          >
            Retry saved game
          </Button>
        </div>
      )}
      {game && service && (
        <>
          {capabilities.data?.localInventory && client.savedGameMembership && (
            <GameLibraryMembership
              key={game.gameId}
              gameId={game.gameId}
              clientId={client.id}
              service={client.savedGameMembership}
            />
          )}
          {canPlay && playCapabilities && client.retroArchSetup && (
            <GameRetroArchPlay
              gameId={game.gameId}
              clientId={client.id}
              service={client.retroArchSetup}
              identity={service}
              capabilities={playCapabilities}
              heading={heading}
              selectedCopy={selectedCopy}
            />
          )}
          <h2 id={achievementsHeading} tabIndex={-1} ref={achievements}>
            Achievements
          </h2>
          <GameAchievementSets
            key={game.gameId}
            gameId={game.gameId}
            clientId={client.id}
            service={client.retroAchievementsSets}
            revision={library.overview.revision}
            requestedSet={set}
            {...(workingOn && profiles
              ? {
                  renderWorkingOn: (setId) => (
                    <GameWorkingOn
                      gameId={game.gameId}
                      setId={setId}
                      clientId={client.id}
                      profiles={profiles}
                      service={workingOn}
                    />
                  ),
                }
              : {})}
            onViewSet={(setId) => void showSet(setId)}
          >
            <RetroAchievementsProgress
              gameId={game.gameId}
              clientId={client.id}
              service={service}
              canManageKey={capabilities.data?.raWebApiCredentials === true}
              labelledBy={achievementsHeading}
              achievementView={{
                filter: achievementFilter ?? 'all',
                onFilterChange: (filter) =>
                  void navigate({
                    search: (current) => {
                      const next = { ...current };
                      if (filter === 'all') delete next.achievementFilter;
                      else next.achievementFilter = filter;
                      return next;
                    },
                    state: true,
                    replace: true,
                    resetScroll: false,
                  }),
              }}
            />
          </GameAchievementSets>
          {capabilities.data?.localInventory &&
            client.raPlayerGoal &&
            client.retroAchievementsProfiles && (
              <GameFinishGoal
                gameId={game.gameId}
                clientId={client.id}
                revision={library.overview.revision}
                profiles={client.retroAchievementsProfiles}
                sets={client.retroAchievementsSets}
                service={client.raPlayerGoal}
                onBrowseAchievements={(setId) => {
                  void showSet(setId, true).then(() => achievements.current?.focus());
                }}
              />
            )}
          {result.isSuccess && capabilities.data?.localInventory && client.launchModePreference && (
            <LaunchModeSetting
              key={game.gameId}
              clientId={client.id}
              gameId={game.gameId}
              service={client.launchModePreference}
            />
          )}
          <details className="ra-game-index-details">
            <summary>{indexed ? 'Game index details' : 'Saved game details'}</summary>
            {indexed && (
              <p>{indexed.publishedAchievements} published achievements in the saved index.</p>
            )}
            <p>
              {indexed
                ? indexed.captureKind === 'web_api'
                  ? 'Web API response'
                  : 'Offline capture'
                : 'Saved public game page'}{' '}
              · <time dateTime={game.capturedAt}>{formatDate(game.capturedAt)}</time>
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
