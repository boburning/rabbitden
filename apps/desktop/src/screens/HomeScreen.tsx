import { skipToken, useQuery } from '@tanstack/react-query';
import { Link } from '@tanstack/react-router';
import {
  useCallback,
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
import { RetroAchievementsProgress } from '../components/RetroAchievementsProgress';
import { RetroArchPlay } from '../components/RetroArchPlay';
import { useApplication } from '../lib/application-context';
import { errorMessage } from '../lib/errors';
import {
  applicationKeys,
  capabilitiesQueryOptions,
  retroArchPlayProfile,
  useHomeRetroArchPlayTarget,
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
  capabilities: RetroArchPlayCapabilities;
};

function HomeFeature(props: HomePlayProps) {
  const { clientId, heading } = props;
  const { client } = useApplication();
  const { homeGameChoice, savedLibraryGames } = client;
  const selection = useQuery({
    queryKey: applicationKeys.homeGameChoice(clientId),
    queryFn: homeGameChoice?.read ?? skipToken,
    networkMode: 'always',
    retry: false,
  });
  const chosen = selection.data;
  const [focusRequest, setFocusRequest] = useState(0);
  const consumedFocus = useRef(0);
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
      {homeGameChoice && selection.isPending ? (
        <p role="status">Loading Home…</p>
      ) : homeGameChoice && selection.isError ? (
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
      ) : chosen && client.retroAchievements ? (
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
            <Link
              className="text-button"
              to="/game/$gameId"
              params={{ gameId: String(chosen.gameId) }}
            >
              View game
            </Link>
          </HomeFeaturedCopy>
          <LibraryLink />
        </>
      ) : (
        <HomeRetroArchPlay {...props} onPrimaryAction={onPrimaryAction} />
      )}
      {homeGameChoice && savedLibraryGames && (
        <HomeGameChooser
          clientId={clientId}
          savedGames={savedLibraryGames}
          choice={homeGameChoice}
          gameId={chosen?.gameId}
          available={selection.isSuccess}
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
  onPrimaryAction,
}: HomePlayProps & { onPrimaryAction: (element: HTMLElement | null) => void }) {
  const { client, data } = useApplication();
  const [recoveryTarget, setRecoveryTarget] = useState<RetroArchPlayTarget | null>(null);
  const {
    recent,
    launch,
    target: selected,
  } = useHomeRetroArchPlayTarget(clientId, service, capabilities);
  // A recent-play refresh can omit a refused copy. Keep its recovery visible
  // while allowing a newly verified listing for that copy to take over.
  const target =
    recoveryTarget && !launch && selected?.copyId !== recoveryTarget.copyId
      ? recoveryTarget
      : selected;
  const colorTarget = target?.system === 'game_boy' && target.listingCaptureSha256 !== undefined;
  const profile = target && retroArchPlayProfile(capabilities, target.system, colorTarget);
  const listingCaptureSha256 = target?.listingCaptureSha256;
  const isGameBoyAdvance = target?.system === 'game_boy_advance';
  const { match, saved } = useRetroArchGameMatch(
    clientId,
    client.retroAchievements,
    isGameBoyAdvance && !launch ? target : undefined,
  );
  const ownerGameId = launch
    ? launch.ownerGameId
    : match?.listing?.pageGameId === target?.pageGameId &&
        match?.listing?.captureSha256 === listingCaptureSha256
      ? match?.game.gameId
      : undefined;
  const refreshingRecent = !launch && recent.isFetching;
  const readingOwner =
    isGameBoyAdvance && !launch && client.retroAchievements !== null && saved.isFetching;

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
          ].join(':')}
          focusFallback={
            profile !== 'windows' || target.system === 'game_boy' ? heading : undefined
          }
        >
          <h2>{target.fileName}</h2>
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
              target.system === 'game_boy_advance' ? setRecoveryTarget : undefined
            }
            allowStart={!refreshingRecent && !readingOwner}
            expectedOwnerGameId={isGameBoyAdvance ? ownerGameId : undefined}
            system={target.system}
            profile={profile}
            listingCaptureSha256={listingCaptureSha256}
            gameBoyColorRaw={colorTarget}
          />
          {client.retroAchievements &&
            target.system !== 'super_nintendo' &&
            target.system !== 'game_boy_advance' && (
              <HomeGameProgress
                key={[target.copyId, target.sourceSha256, target.raHash].join(':')}
                clientId={clientId}
                service={client.retroAchievements}
                target={target}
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
  useLayoutEffect(() => {
    const region = article.current;
    const fallback = focusFallback?.current;
    return () => {
      if (fallback?.isConnected && region?.contains(document.activeElement)) fallback.focus();
    };
  }, [focusFallback]);
  return (
    <article className="home-play-copy" ref={article}>
      {children}
    </article>
  );
}

function HomeGameProgress({
  clientId,
  service,
  target,
  canManageKey,
}: Pick<RetroAchievementsRequest, 'clientId' | 'service'> & {
  target: RetroArchPlayTarget;
  canManageKey: boolean;
}) {
  const label = useId();
  const { match } = useRetroArchGameMatch(clientId, service, target);
  if (!match) return null;
  const { gameId } = match.game;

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
