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
  retroArchPlayTargetFromRequest,
  useSavedRetroAchievementsCheck,
  type RetroAchievementsRequest,
  type RetroArchPlayTarget,
  type RetroArchSetupClient,
} from '../lib/library-queries';

export function HomeScreen() {
  const heading = useRef<HTMLHeadingElement>(null);
  const { client } = useApplication();
  const capabilities = useQuery(capabilitiesQueryOptions(client));
  const linuxGameBoy =
    capabilities.data?.retroarchGameBoyPlay === true && !capabilities.data.emulatorLaunch;
  const service = capabilities.data?.emulatorLaunch || linuxGameBoy ? client.retroArchSetup : null;

  return (
    <section className="home-play">
      <h1 ref={heading} tabIndex={-1}>
        Home
      </h1>
      {service ? (
        <HomeRetroArchPlay
          key={client.id}
          clientId={client.id}
          service={service}
          heading={heading}
          linuxGameBoy={linuxGameBoy}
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
  linuxGameBoy,
}: {
  clientId: string;
  service: RetroArchSetupClient;
  heading: RefObject<HTMLHeadingElement | null>;
  linuxGameBoy: boolean;
}) {
  const { client, data } = useApplication();
  const recent = useQuery(recentRetroArchPlayQueryOptions(clientId, service));
  const launch = useMutationState({
    filters: { mutationKey: retroArchPlayKey(clientId), status: 'pending' },
    select: (mutation) => retroArchPlayTargetFromRequest(mutation.state.variables),
  })
    .filter((target) => !linuxGameBoy || target?.system === 'game_boy')
    .at(-1);
  const target = launch ?? recent.data;
  const system = target?.system ?? 'nes_famicom';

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
      {target ? (
        <HomeFeaturedCopy
          key={[target.copyId, target.sourceSha256, target.pageGameId, system].join(':')}
          focusFallback={system === 'game_boy' ? heading : undefined}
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
            system={system}
            profile={linuxGameBoy ? 'linux_game_boy' : 'windows'}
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
        <p>
          {linuxGameBoy
            ? 'Play a checked Game Boy cartridge from Library to find it here.'
            : 'Play a checked game from Library to find it here.'}
        </p>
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
    <details className="home-play-progress" key={gameId}>
      <summary id={label}>Saved achievement progress</summary>
      <RetroAchievementsProgress
        clientId={clientId}
        service={service}
        gameId={gameId}
        canManageKey={canManageKey}
        labelledBy={label}
      />
    </details>
  );
}

function LibraryLink() {
  return (
    <Link to="/library" search={{}} className="button secondary">
      Open Library
    </Link>
  );
}
