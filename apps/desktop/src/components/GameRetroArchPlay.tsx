import { useId, useLayoutEffect, useRef, type RefObject } from 'react';

import { Button } from '@/components/ui/button';

import { errorMessage } from '../lib/errors';
import {
  retroArchPlayProfile,
  useRetroArchGameMatch,
  useRetroArchPlayTarget,
  type RetroAchievementsRequest,
  type RetroArchPlayCapabilities,
  type RetroArchPlayTarget,
  type RetroArchSetupClient,
} from '../lib/library-queries';
import { RetroArchPlay } from './RetroArchPlay';

type Props = {
  gameId: number;
  clientId: string;
  service: RetroArchSetupClient;
  identity: RetroAchievementsRequest['service'];
  capabilities: RetroArchPlayCapabilities;
  heading: RefObject<HTMLHeadingElement | null>;
  selectedCopy: RetroArchPlayTarget | undefined;
};

export function GameRetroArchPlay(props: Props) {
  const { clientId, service, capabilities, selectedCopy } = props;
  const {
    recent,
    launch,
    target: recentOrActive,
  } = useRetroArchPlayTarget(clientId, service, capabilities, !selectedCopy);
  const target = selectedCopy ?? recentOrActive;
  if (!selectedCopy && !launch && recent.isError) {
    return (
      <div className="ra-game-recovery">
        <p role="status">Recent play could not be loaded. {errorMessage(recent.error)}</p>
        <Button
          type="button"
          variant="secondary"
          disabled={recent.isFetching}
          focusableWhenDisabled
          onClick={() => {
            props.heading.current?.focus({ preventScroll: true });
            void recent.refetch();
          }}
        >
          Reload recent play
        </Button>
      </div>
    );
  }
  const profile = target && retroArchPlayProfile(capabilities, target.system);
  if (!target || !profile) return null;
  const launchPending =
    launch?.copyId === target.copyId &&
    launch.sourceSha256 === target.sourceSha256 &&
    launch.pageGameId === target.pageGameId &&
    launch.raHash === target.raHash &&
    launch.system === target.system;
  return (
    <VerifiedGamePlay
      key={[
        clientId,
        props.gameId,
        target.copyId,
        target.sourceSha256,
        target.pageGameId,
        target.raHash,
        target.system,
        profile,
      ].join(':')}
      {...props}
      target={target}
      profile={profile}
      launchPending={launchPending}
    />
  );
}

type VerifiedPlayProps = Omit<Props, 'capabilities'> & {
  target: RetroArchPlayTarget;
  profile: NonNullable<ReturnType<typeof retroArchPlayProfile>>;
};

function VerifiedGamePlay({
  launchPending,
  ...props
}: VerifiedPlayProps & { launchPending: boolean }) {
  const { match, pending } = useRetroArchGameMatch(props.clientId, props.identity, props.target);
  const matchesGame = match?.game.gameId === props.gameId;
  const allowStart = matchesGame && match.listing?.pageGameId === props.target.pageGameId;
  if (!matchesGame || (!allowStart && !launchPending)) {
    return props.selectedCopy && !pending ? (
      <p role="status">This copy is no longer ready to play. Check it again in Library.</p>
    ) : null;
  }
  return <GamePlayControls {...props} allowStart={allowStart} />;
}

function GamePlayControls({
  clientId,
  service,
  heading,
  target,
  profile,
  allowStart,
}: VerifiedPlayProps & {
  allowStart: boolean;
}) {
  const label = useId();
  const section = useRef<HTMLElement>(null);
  useLayoutEffect(() => {
    const region = section.current;
    const fallback = heading.current;
    return () => {
      if (fallback?.isConnected && region?.contains(document.activeElement)) {
        fallback.focus({ preventScroll: true });
      }
    };
  }, [heading]);

  return (
    <section ref={section} aria-labelledby={label} className="ra-game-play">
      <h2 id={label}>Play setup</h2>
      <p>{target.fileName}</p>
      <RetroArchPlay
        clientId={clientId}
        service={service}
        {...target}
        profile={profile}
        surface="game"
        allowStart={allowStart}
      />
    </section>
  );
}
