import { useMutationState, useQuery } from '@tanstack/react-query';
import { Link } from '@tanstack/react-router';
import { useId, useLayoutEffect, useRef, type ReactNode, type RefObject } from 'react';

import { Button } from '@/components/ui/button';

import { RetroAchievementsProgress } from '../components/RetroAchievementsProgress';
import { RetroArchPlay } from '../components/RetroArchPlay';
import { useApplication } from '../lib/application-context';
import { errorMessage } from '../lib/errors';
import {
  capabilitiesQueryOptions,
  GAME_BOY_SYSTEM_ID,
  NES_FAMICOM_SYSTEM_ID,
  recentRetroArchPlayQueryOptions,
  retroArchPlayKey,
  retroArchPlayProfile,
  retroArchPlayTargetFromRequest,
  useSavedRetroAchievementsCheck,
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
    retroArchPlayProfile(capabilities, 'nes_famicom');

  return (
    <section className="home-play">
      <h1 ref={heading} tabIndex={-1}>
        Home
      </h1>
      {canPlay && capabilities && client.retroArchSetup ? (
        <HomeRetroArchPlay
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

function HomeRetroArchPlay({
  clientId,
  service,
  heading,
  capabilities,
}: {
  clientId: string;
  service: RetroArchSetupClient;
  heading: RefObject<HTMLHeadingElement | null>;
  capabilities: RetroArchPlayCapabilities;
}) {
  const { client, data } = useApplication();
  const recent = useQuery(recentRetroArchPlayQueryOptions(clientId, service));
  const launch = useMutationState({
    filters: { mutationKey: retroArchPlayKey(clientId), status: 'pending' },
    select: (mutation) => retroArchPlayTargetFromRequest(mutation.state.variables),
  })
    .filter((target) => target && retroArchPlayProfile(capabilities, target.system))
    .at(-1);
  const target = launch ?? recent.data;
  const profile = target && retroArchPlayProfile(capabilities, target.system);

  return (
    <>
      {!launch && recent.isError && (
        <div className="home-play-recovery">
          <p role="status">Recent play could not be loaded. {errorMessage(recent.error)}</p>
          <Button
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
          key={[target.copyId, target.sourceSha256, target.pageGameId, target.system].join(':')}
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
            system={target.system}
            profile={profile}
          />
          {client.retroAchievements && (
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
      <LibraryLink />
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
  const saved = useSavedRetroAchievementsCheck({
    clientId,
    service,
    copyId: target.copyId,
    systemId: target.system === 'game_boy' ? GAME_BOY_SYSTEM_ID : NES_FAMICOM_SYSTEM_ID,
    sha256: target.sourceSha256,
    available: true,
  });
  const ownership = saved.data?.ownership;
  if (
    !saved.isSuccess ||
    ownership?.state !== 'matched' ||
    saved.data.identity.observation?.raHash !== target.raHash
  ) {
    return null;
  }
  const gameId = ownership.game.gameId;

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

function LibraryLink() {
  return (
    <Link to="/library" search={{}} className="button secondary">
      Open Library
    </Link>
  );
}
