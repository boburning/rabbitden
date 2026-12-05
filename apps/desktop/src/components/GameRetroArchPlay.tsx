import { useId, useLayoutEffect, useRef, type RefObject } from 'react';

import {
  retroArchPlayProfile,
  useRetroArchOwningGame,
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
};

export function GameRetroArchPlay(props: Props) {
  const { clientId, service, capabilities } = props;
  const { target } = useRetroArchPlayTarget(clientId, service, capabilities);
  const profile = target && retroArchPlayProfile(capabilities, target.system);
  if (!target || !profile) return null;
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
    />
  );
}

type VerifiedPlayProps = Omit<Props, 'capabilities'> & {
  target: RetroArchPlayTarget;
  profile: NonNullable<ReturnType<typeof retroArchPlayProfile>>;
};

function VerifiedGamePlay(props: VerifiedPlayProps) {
  const owner = useRetroArchOwningGame(props.clientId, props.identity, props.target);
  if (owner?.gameId !== props.gameId) return null;
  return <GamePlayControls {...props} />;
}

function GamePlayControls({ clientId, service, heading, target, profile }: VerifiedPlayProps) {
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
      />
    </section>
  );
}
