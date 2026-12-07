import { skipToken, useQuery } from '@tanstack/react-query';
import { Link } from '@tanstack/react-router';
import {
  useCallback,
  useEffectEvent,
  useId,
  useLayoutEffect,
  useRef,
  useState,
  type ReactNode,
  type RefObject,
} from 'react';

import { Button } from '@/components/ui/button';

import { GameRetroArchPlay } from '../components/GameRetroArchPlay';
import { HomeGameChooser } from '../components/HomeGameChooser';
import { HomePlayPlan } from '../components/HomePlayPlan';
import { RetroAchievementsProgress } from '../components/RetroAchievementsProgress';
import { RetroArchPlay } from '../components/RetroArchPlay';
import { useApplication } from '../lib/application-context';
import { errorMessage } from '../lib/errors';
import {
  applicationKeys,
  capabilitiesQueryOptions,
  retroArchPlayProfile,
  useActiveRetroArchLaunch,
  useRecentHomeRetroArchPlay,
  useRetroArchGameMatch,
  type RetroAchievementsRequest,
  type RetroArchPlayCapabilities,
  type RetroArchPlayTarget,
  type RetroArchSetupClient,
} from '../lib/library-queries';

export function HomeScreen() {
  const heading = useRef<HTMLHeadingElement>(null);
  const { client } = useApplication();
  const { data: capabilities } = useQuery(capabilitiesQueryOptions(client));
  const canPlay =
    retroArchPlayProfile(capabilities, 'game_boy') ||
    retroArchPlayProfile(capabilities, 'nes_famicom') ||
    retroArchPlayProfile(capabilities, 'super_nintendo') ||
    retroArchPlayProfile(capabilities, 'game_boy_advance');

  return (
    <section className="home-play">
      <h1 ref={heading} tabIndex={-1}>
        Home
      </h1>
      {canPlay && capabilities && client.retroArchSetup ? (
        <HomeFeature
          key={client.id}
          clientId={client.id}
          service={client.retroArchSetup}
          heading={heading}
          capabilities={capabilities}
        />
      ) : (
        <LibraryLink />
      )}
    </section>
  );
}

type HomePlayProps = {
  clientId: string;
  service: RetroArchSetupClient;
  heading: RefObject<HTMLHeadingElement | null>;
  capabilities: RetroArchPlayCapabilities & { localInventory: boolean };
};

function HomeFeature(props: HomePlayProps) {
  const { clientId, heading } = props;
  const { client, activeRetroArchRequest } = useApplication();
  const { homeGameChoice, savedLibraryGames } = client;
  const selection = useQuery({
    queryKey: applicationKeys.homeGameChoice(clientId),
    queryFn: homeGameChoice?.read ?? skipToken,
    networkMode: 'always',
    retry: false,
  });
  const chosen = selection.data;
  const { launch } = useActiveRetroArchLaunch(clientId, props.capabilities, activeRetroArchRequest);
  const showCapturedLaunch = launch && (!chosen || launch.ownerGameId !== chosen.gameId);
  const [focusRequest, setFocusRequest] = useState(0);
  const consumedFocus = useRef(0);
  const sessionLinkRef = useCallback(
    (link: HTMLAnchorElement | null) => {
      if (!link) return;
      return () => {
        if (document.activeElement === link) heading.current?.focus();
      };
    },
    [heading],
  );
  const focusHeading = () => heading.current?.focus({ preventScroll: true });
  const requestActionFocus = () => {
    if (heading.current && document.activeElement === heading.current) {
      setFocusRequest((request) => request + 1);
    }
  };
  const onPrimaryAction = useCallback(
    (action: HTMLElement | null) => {
      if (!action || consumedFocus.current === focusRequest) return;
      consumedFocus.current = focusRequest;
      if (document.activeElement === heading.current) action.focus();
    },
    [focusRequest, heading],
  );

  return (
    <>
      {!launch && homeGameChoice && selection.isPending ? (
        <p role="status">Loading Home…</p>
      ) : !launch && homeGameChoice && selection.isError ? (
        <div className="home-play-recovery">
          <p role="status">Could not load the Home game. {errorMessage(selection.error)}</p>
          <Button
            type="button"
            variant="secondary"
            onClick={() => void selection.refetch()}
            ref={onPrimaryAction}
          >
            Reload Home game
          </Button>
          <LibraryLink />
        </div>
      ) : !showCapturedLaunch && chosen && client.retroAchievements ? (
        <>
          <HomeFeaturedCopy key={chosen.gameId} focusFallback={heading}>
            <h2>{chosen.title}</h2>
            <GameRetroArchPlay
              {...props}
              gameId={chosen.gameId}
              identity={client.retroAchievements}
              selectedCopy={undefined}
              surface="home"
              onPrimaryAction={onPrimaryAction}
            />
            {props.capabilities.localInventory &&
            client.raPlayerGoal &&
            client.retroAchievementsProfiles ? (
              <HomePlayPlan
                clientId={clientId}
                gameId={chosen.gameId}
                profiles={client.retroAchievementsProfiles}
                wrapUps={client.raGameWrapUps}
              />
            ) : (
              <Link
                className="text-button"
                to="/game/$gameId"
                params={{ gameId: String(chosen.gameId) }}
              >
                View game
              </Link>
            )}
          </HomeFeaturedCopy>
          <LibraryLink />
        </>
      ) : (
        <HomeRetroArchPlay
          {...props}
          launch={launch}
          restoreHomeChoice={Boolean(homeGameChoice && (chosen || !selection.isSuccess))}
          onPrimaryAction={onPrimaryAction}
        />
      )}
      {launch && (
        <Link ref={sessionLinkRef} className="text-button" to="/session">
          View current session
        </Link>
      )}
      {homeGameChoice && savedLibraryGames && (
        <HomeGameChooser
          clientId={clientId}
          savedGames={savedLibraryGames}
          choice={homeGameChoice}
          gameId={chosen?.gameId}
          available={selection.isSuccess && !launch}
          onStartRead={focusHeading}
          onChosen={requestActionFocus}
        />
      )}
    </>
  );
}

function HomeRetroArchPlay({
  clientId,
  service,
  heading,
  capabilities,
  launch,
  restoreHomeChoice,
  onPrimaryAction,
}: HomePlayProps & {
  launch: ReturnType<typeof useActiveRetroArchLaunch>['launch'];
  restoreHomeChoice: boolean;
  onPrimaryAction: (element: HTMLElement | null) => void;
}) {
  const { client, data } = useApplication();
  const [recoveryTarget, setRecoveryTarget] = useState<RetroArchPlayTarget | null>(null);
  const recent = useRecentHomeRetroArchPlay(clientId, service, capabilities);
  const selected = launch?.target ?? recent.data;
  // A recent-play refresh can omit a refused copy. Keep its recovery visible
  // while allowing a newly verified listing for that copy to take over.
  const target =
    recoveryTarget && !launch && selected?.copyId !== recoveryTarget.copyId
      ? recoveryTarget
      : selected;
  const colorTarget = target?.system === 'game_boy' && target.listingCaptureSha256 !== undefined;
  const profile = target && retroArchPlayProfile(capabilities, target.system, colorTarget);
  const listingCaptureSha256 = target?.listingCaptureSha256;
  const { match, saved, listing } = useRetroArchGameMatch(
    clientId,
    client.retroAchievements,
    target ?? undefined,
  );
  const currentListing =
    target &&
    listing?.pageGameId === target.pageGameId &&
    (listingCaptureSha256 === undefined || listing.captureSha256 === listingCaptureSha256);
  const currentOwnerGameId = currentListing ? match?.game.gameId : undefined;
  const recentSuperNintendo = !launch && target?.system === 'super_nintendo';
  const recordedOwner = target?.recentOwnerGameId ?? null;
  const ownerGameId = launch
    ? launch.ownerGameId
    : recentSuperNintendo
      ? recordedOwner
      : currentOwnerGameId;
  const progressGameId = launch ? launch.ownerGameId : match?.game.gameId;
  const refreshingRecent = !launch && recent.isFetching;
  const readingOwner = !launch && saved.isFetching;
  const checkingRecent = recentSuperNintendo && saved.isPending && readingOwner;
  const needsRecentCheck =
    recentSuperNintendo &&
    !checkingRecent &&
    (!currentListing ||
      (recordedOwner === null
        ? saved.data?.ownership?.state !== 'unknown'
        : recordedOwner !== currentOwnerGameId));

  return (
    <>
      {!launch && recent.isError && (
        <div className="home-play-recovery">
          <p role="status">Recent play could not be loaded. {errorMessage(recent.error)}</p>
          <Button
            ref={recent.isFetching ? undefined : onPrimaryAction}
            type="button"
            variant="secondary"
            disabled={recent.isFetching}
            focusableWhenDisabled
            onClick={() => {
              heading.current?.focus();
              void recent.refetch();
            }}
          >
            Reload recent play
          </Button>
        </div>
      )}
      {target && profile ? (
        <HomeFeaturedCopy
          key={[
            target.copyId,
            target.sourceSha256,
            target.pageGameId,
            target.system,
            listingCaptureSha256,
            target.system === 'super_nintendo' ? ownerGameId : undefined,
            needsRecentCheck,
          ].join(':')}
          focusFallback={
            restoreHomeChoice || profile !== 'windows' || target.system === 'game_boy'
              ? heading
              : undefined
          }
        >
          <h2>{target.fileName}</h2>
          {checkingRecent ? (
            <p role="status">Checking the saved game match…</p>
          ) : needsRecentCheck ? (
            <>
              <p role="status">
                {saved.isError
                  ? 'Could not check the saved game match.'
                  : 'The copy or its saved game match changed.'}
              </p>
              <Link
                ref={onPrimaryAction}
                to="/library"
                search={{ q: target.fileName }}
                state={{ librarySelectedCopy: { id: target.copyId, sha256: target.sourceSha256 } }}
                className="text-button"
              >
                Check file in Library
              </Link>
            </>
          ) : (
            <RetroArchPlay
              clientId={clientId}
              service={service}
              copyId={target.copyId}
              fileName={target.fileName}
              sourceSha256={target.sourceSha256}
              pageGameId={target.pageGameId}
              raHash={target.raHash}
              surface="home"
              onPrimaryAction={refreshingRecent || readingOwner ? undefined : onPrimaryAction}
              onCopyRecoveryChange={
                target.system === 'super_nintendo'
                  ? (copy) =>
                      setRecoveryTarget(
                        copy && typeof ownerGameId === 'number'
                          ? { ...copy, recentOwnerGameId: ownerGameId }
                          : copy,
                      )
                  : target.system === 'game_boy_advance'
                    ? setRecoveryTarget
                    : undefined
              }
              allowStart={
                !refreshingRecent && !readingOwner && (!recentSuperNintendo || recent.isSuccess)
              }
              expectedOwnerGameId={ownerGameId}
              system={target.system}
              profile={profile}
              listingCaptureSha256={listingCaptureSha256}
              gameBoyColorRaw={colorTarget}
            />
          )}
          {capabilities.localInventory &&
            typeof ownerGameId === 'number' &&
            !refreshingRecent &&
            !readingOwner &&
            !needsRecentCheck &&
            client.raPlayerGoal &&
            client.retroAchievementsProfiles && (
              <HomePlayPlan
                clientId={clientId}
                gameId={ownerGameId}
                profiles={client.retroAchievementsProfiles}
                wrapUps={client.raGameWrapUps}
              />
            )}
          {client.retroAchievements &&
            typeof progressGameId === 'number' &&
            target.system !== 'super_nintendo' &&
            target.system !== 'game_boy_advance' && (
              <HomeGameProgress
                key={[target.copyId, target.sourceSha256, target.raHash].join(':')}
                clientId={clientId}
                service={client.retroAchievements}
                gameId={progressGameId}
                canManageKey={data.raWebApiCredentials}
              />
            )}
        </HomeFeaturedCopy>
      ) : recent.isPending ? (
        <p>Loading recent play…</p>
      ) : recent.isSuccess ? (
        <p>Play a checked game from Library to find it here.</p>
      ) : null}
      <LibraryLink
        onReady={recent.isSuccess && !recent.isFetching && !target ? onPrimaryAction : undefined}
      />
    </>
  );
}

function HomeFeaturedCopy({
  focusFallback,
  children,
}: {
  focusFallback: RefObject<HTMLHeadingElement | null> | undefined;
  children: ReactNode;
}) {
  const article = useRef<HTMLElement>(null);
  const restoreFocus = useEffectEvent((region: HTMLElement | null) => {
    const fallback = focusFallback?.current;
    if (fallback?.isConnected && region?.contains(document.activeElement)) fallback.focus();
  });
  useLayoutEffect(() => {
    const region = article.current;
    return () => restoreFocus(region);
  }, []);
  return (
    <article className="home-play-copy" ref={article}>
      {children}
    </article>
  );
}

function HomeGameProgress({
  clientId,
  service,
  gameId,
  canManageKey,
}: Pick<RetroAchievementsRequest, 'clientId' | 'service'> & {
  gameId: number;
  canManageKey: boolean;
}) {
  const label = useId();
  return (
    <div key={gameId}>
      <Link className="text-button" to="/game/$gameId" params={{ gameId: String(gameId) }}>
        View achievements
      </Link>
      <details className="home-play-progress">
        <summary id={label}>Saved achievement progress</summary>
        <RetroAchievementsProgress
          clientId={clientId}
          service={service}
          gameId={gameId}
          canManageKey={canManageKey}
          labelledBy={label}
        />
      </details>
    </div>
  );
}

function LibraryLink({
  onReady,
}: { onReady?: ((link: HTMLAnchorElement | null) => void) | undefined } = {}) {
  return (
    <Link ref={onReady} to="/library" search={{}} className="button secondary">
      Open Library
    </Link>
  );
}
