import { skipToken, useQuery } from '@tanstack/react-query';
import { Link, useLocation, useNavigate, useParams, useSearch } from '@tanstack/react-router';
import { useId, useRef, type ReactNode } from 'react';

import { Button } from '@/components/ui/button';

import { GameAchievementSets } from '../components/GameAchievementSets';
import { GameAllSetProgress } from '../components/GameAllSetProgress';
import {
  GameAdvisoryArtwork,
  GameContentAdvisories,
  OfficialGameDestination,
} from '../components/GameContentAdvisories';
import { GameContributorCredits } from '../components/GameContributorCredits';
import { GameFinishGoal, gamePlayPlanSection } from '../components/GameFinishGoal';
import { GameLibraryMembership } from '../components/GameLibraryMembership';
import { GameMemories } from '../components/GameMemories';
import { GameRetroArchPlay } from '../components/GameRetroArchPlay';
import { GameWorkingOn } from '../components/GameWorkingOn';
import { GameWrapUps, gameWrapUpsSection } from '../components/GameWrapUps';
import { LaunchModeSetting } from '../components/LaunchModeSetting';
import { NotificationProfiles } from '../components/NotificationProfiles';
import { RetroAchievementsProgress } from '../components/RetroAchievementsProgress';
import { useApplication } from '../lib/application-context';
import { errorMessage } from '../lib/errors';
import { formatDate } from '../lib/format';
import {
  applicationKeys,
  capabilitiesQueryOptions,
  retroArchPlayProfile,
  savedRaArtworkAdvisoriesQueryOptions,
  savedRaContentAdvisoriesQueryOptions,
  useGameAchievementSets,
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
  const setView = useGameAchievementSets(
    client.id,
    client.retroAchievementsSets,
    game?.gameId ?? null,
    library.overview.revision,
    set,
  );
  const viewedSetId = setView.viewedSet?.setId;
  const advisoryService = client.raContentAdvisories;
  const advisories = useQuery(
    savedRaContentAdvisoriesQueryOptions(
      client.id,
      advisoryService,
      game?.gameId ?? null,
      viewedSetId,
      library.overview.revision,
    ),
  );
  const artworkAdvisories = useQuery(
    savedRaArtworkAdvisoriesQueryOptions(
      client.id,
      advisoryService,
      game?.gameId ?? null,
      library.overview.revision,
    ),
  );
  const openingAdvisories =
    advisoryService !== null &&
    ((setView.canReadSets && setView.result.isPending) ||
      (viewedSetId !== undefined && advisories.isPending));
  const openingArtwork = Boolean(advisoryService && game && artworkAdvisories.isPending);
  const knownArtworkAdvisory =
    Boolean(artworkAdvisories.data?.length) ||
    Boolean(advisories.data?.advisories?.some((notice) => notice.gameId === gameId));
  const guardArtwork = knownArtworkAdvisory || artworkAdvisories.isError;
  const iconSource =
    game && game.gameId === gameId && library.canScan && !openingAdvisories && !openingArtwork
      ? client.cachedGamePageIconUrl?.(game.gameId)
      : undefined;
  const indexed = game?.source.kind === 'game_index' ? game.source : null;
  const playCapabilities = capabilities.data;
  const workingOn = capabilities.data?.localInventory ? client.raWorkingOn : null;
  const profiles = client.retroAchievementsProfiles;
  const goal = capabilities.data?.localInventory ? client.raPlayerGoal : null;
  const wrapUps = capabilities.data?.localInventory ? client.raGameWrapUps : null;
  const canPlay =
    retroArchPlayProfile(playCapabilities, 'game_boy') ||
    retroArchPlayProfile(playCapabilities, 'nes_famicom') ||
    retroArchPlayProfile(playCapabilities, 'game_boy', true) ||
    retroArchPlayProfile(playCapabilities, 'super_nintendo') ||
    retroArchPlayProfile(playCapabilities, 'game_boy_advance');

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
        {gameId === null ? (
          <h1 ref={heading} tabIndex={-1}>
            Game achievements
          </h1>
        ) : (
          <div className="ra-game-title">
            <div>
              <h1 ref={heading} tabIndex={-1}>
                {game?.title ?? 'Game achievements'}
              </h1>
              <p>RetroAchievements game {gameId}</p>
            </div>
            <GameAdvisoryArtwork
              key={JSON.stringify([
                gameId,
                viewedSetId,
                advisories.data?.pageSha256,
                artworkAdvisories.data?.map((item) => item.pageSha256),
                artworkAdvisories.isError,
              ])}
              guarded={guardArtwork}
              source={iconSource}
            />
          </div>
        )}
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
      {gameId !== null && !game && (!service || !result.isPending) && (
        <OfficialGameDestination gameId={gameId} setId={undefined} />
      )}
      {game && service && (
        <>
          {capabilities.data?.localInventory && client.savedGameMembership && (
            <GameLibraryMembership
              key={`membership-${game.gameId}`}
              gameId={game.gameId}
              clientId={client.id}
              service={client.savedGameMembership}
              shelves={client.manualShelves}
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
            key={`achievement-sets-${game.gameId}`}
            view={setView}
            progress={
              client.readSavedGameSetProgress &&
              profiles && (
                <GameAllSetProgress
                  gameId={game.gameId}
                  clientId={client.id}
                  profiles={profiles}
                  read={client.readSavedGameSetProgress}
                  revision={library.overview.revision}
                  viewedSet={
                    setView.additionalSet && setView.catalog
                      ? {
                          setId: setView.additionalSet.setId,
                          captureSha256: setView.catalog.captureSha256,
                          reloadCatalog: setView.result.refetch,
                        }
                      : undefined
                  }
                />
              )
            }
            advisories={
              advisoryService && (
                <GameContentAdvisories
                  key={`${game.gameId}:${viewedSetId}`}
                  gameId={game.gameId}
                  setId={viewedSetId}
                  evidence={advisories.data}
                  artwork={artworkAdvisories.data}
                  opening={openingAdvisories || openingArtwork}
                  error={advisories.error ?? artworkAdvisories.error}
                  reload={() => {
                    if (viewedSetId !== undefined && advisories.isError) void advisories.refetch();
                    if (artworkAdvisories.isError) void artworkAdvisories.refetch();
                  }}
                />
              )
            }
            {...(workingOn && profiles
              ? {
                  renderWorkingOn: (setId) => (
                    <GameWorkingOn
                      gameId={game.gameId}
                      setId={setId}
                      clientId={client.id}
                      profiles={profiles}
                      service={workingOn}
                      notes={client.raWorkingOnNotes}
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
          {goal && profiles && (
            <GameFinishGoal
              gameId={game.gameId}
              clientId={client.id}
              revision={library.overview.revision}
              profiles={profiles}
              sets={client.retroAchievementsSets}
              service={goal}
              sectionLink={
                wrapUps && (
                  <GameSectionLink gameId={game.gameId} section={gameWrapUpsSection}>
                    Go to Wrap-ups
                  </GameSectionLink>
                )
              }
              onBrowseAchievements={(setId) => {
                void showSet(setId, true).then(() => achievements.current?.focus());
              }}
            />
          )}
          {wrapUps && profiles && (
            <GameWrapUps
              key={`wrap-ups-${client.id}-${game.gameId}`}
              clientId={client.id}
              gameId={game.gameId}
              profiles={profiles}
              service={wrapUps}
              sectionLink={
                goal && (
                  <GameSectionLink gameId={game.gameId} section={gamePlayPlanSection}>
                    Back to Play plan
                  </GameSectionLink>
                )
              }
            />
          )}
          {result.isSuccess && capabilities.data?.localInventory && client.launchModePreference && (
            <LaunchModeSetting
              key={`launch-mode-${game.gameId}`}
              clientId={client.id}
              gameId={game.gameId}
              service={client.launchModePreference}
            />
          )}
          {capabilities.data?.localInventory && client.notificationProfiles && (
            <NotificationProfiles
              key={`notifications-${client.id}-${game.gameId}`}
              clientId={client.id}
              gameId={game.gameId}
              service={client.notificationProfiles}
            />
          )}
          {capabilities.data?.localInventory && client.memories && (
            <GameMemories
              key={`memories-${client.id}-${game.gameId}`}
              clientId={client.id}
              gameId={game.gameId}
              service={client.memories}
              blindMode={client.blindMode}
            />
          )}
          {capabilities.data?.localInventory && client.readSavedGameCredits && (
            <GameContributorCredits
              key={`contributor-credits-${game.gameId}`}
              clientId={client.id}
              gameId={game.gameId}
              readCredits={client.readSavedGameCredits}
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

function GameSectionLink({
  gameId,
  section,
  children,
}: {
  gameId: number;
  section: string;
  children: ReactNode;
}) {
  const alreadyActive = useLocation({ select: (location) => location.hash === section });
  return (
    <Link
      className="text-button"
      to="/game/$gameId"
      params={{ gameId: String(gameId) }}
      hash={section}
      search={true}
      state={true}
      activeOptions={{ exact: true, includeHash: true }}
      activeProps={{ 'aria-current': 'location' }}
      onClick={(event) => {
        if (
          !alreadyActive ||
          event.defaultPrevented ||
          event.button !== 0 ||
          event.metaKey ||
          event.ctrlKey ||
          event.shiftKey ||
          event.altKey
        )
          return;
        const heading = event.currentTarget.ownerDocument.getElementById(section);
        if (!heading) return;
        event.preventDefault();
        heading.focus({ preventScroll: true });
        heading.scrollIntoView({ block: 'start' });
      }}
    >
      {children}
    </Link>
  );
}
