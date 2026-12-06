import { useQuery } from '@tanstack/react-query';
import { Link } from '@tanstack/react-router';
import { useId, useLayoutEffect, useRef, useState, type RefObject } from 'react';

import { Button } from '@/components/ui/button';

import { ApplicationError, errorMessage } from '../lib/errors';
import {
  applicationKeys,
  retroArchPlayProfile,
  useActiveRetroArchLaunch,
  useRetroArchGameMatch,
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
  surface?: 'game' | 'home';
  onPrimaryAction?: (action: HTMLElement | null) => void;
};

export function GameRetroArchPlay(props: Props) {
  const { clientId, service, capabilities, selectedCopy, gameId, heading, onPrimaryAction } = props;
  const [refused, setRefused] = useState<{ gameId: number; target: RetroArchPlayTarget } | null>(
    null,
  );
  const launch = useActiveRetroArchLaunch(clientId, capabilities);
  const preferred = selectedCopy ?? launch?.target;
  const preferredProfile = preferred && profileForTarget(capabilities, preferred);
  const { match, saved } = useRetroArchGameMatch(
    clientId,
    props.identity,
    preferredProfile ? preferred : undefined,
  );
  const matchesGame = match?.game.gameId === gameId;
  const capture = preferred?.listingCaptureSha256;
  const currentListing =
    matchesGame &&
    match.listing?.pageGameId === preferred?.pageGameId &&
    (capture === undefined || match.listing?.captureSha256 === capture);
  const launchPending = samePlayTarget(launch?.target, preferred);
  const startedFromGame = launchPending && launch?.ownerGameId === gameId;
  const activeFromGame =
    startedFromGame ||
    (launchPending &&
      launch?.ownerGameId === undefined &&
      launch?.target.system !== 'game_boy_advance' &&
      matchesGame);
  const usePreferred = activeFromGame || (selectedCopy !== undefined && currentListing);
  const lookup = useQuery({
    queryKey: [...applicationKeys.raGamePlayTargets(clientId), gameId],
    queryFn: () => service.readGamePlayTargets(gameId),
    enabled: !selectedCopy,
    gcTime: 0,
    networkMode: 'always',
    retry: false,
  });
  // Keep the same controls while the lookup's copy becomes the active or recent copy.
  const found =
    !selectedCopy && lookup.isSuccess && lookup.data.length === 1 ? lookup.data[0] : undefined;
  const candidate = usePreferred ? preferred : found;
  // Keep the exact copy's recovery visible if a refreshed lookup removes it.
  const recoveryTarget =
    refused?.gameId === gameId &&
    (!selectedCopy || samePlayTarget(selectedCopy, refused.target)) &&
    !(
      candidate?.copyId === refused.target.copyId &&
      candidate.listingCaptureSha256 !== refused.target.listingCaptureSha256
    )
      ? refused.target
      : undefined;
  const target = recoveryTarget ?? candidate;
  const profile = target && profileForTarget(capabilities, target);

  const copyChanged =
    saved.error instanceof ApplicationError && saved.error.code === 'library_changed';
  if (!startedFromGame && selectedCopy && saved.isError && !copyChanged) {
    return (
      <div className="ra-game-recovery">
        <p role="status">Could not check this copy. {errorMessage(saved.error)}</p>
        <Button
          ref={onPrimaryAction}
          type="button"
          variant="secondary"
          disabled={saved.isFetching}
          focusableWhenDisabled
          onClick={() => {
            heading.current?.focus({ preventScroll: true });
            void saved.refetch();
          }}
        >
          Retry copy check
        </Button>
      </div>
    );
  }
  if (target && profile) {
    const allowStart = usePreferred ? currentListing && !saved.isFetching : !lookup.isFetching;
    return (
      <GamePlayControls
        key={[
          clientId,
          gameId,
          target.copyId,
          target.sourceSha256,
          target.pageGameId,
          target.raHash,
          target.system,
          target.listingCaptureSha256,
          profile,
        ].join(':')}
        {...props}
        target={target}
        profile={profile}
        allowStart={allowStart && samePlayTarget(candidate, target)}
        onCopyRecoveryChange={
          target.system === 'game_boy_advance'
            ? (target) => setRefused(target ? { gameId, target } : null)
            : undefined
        }
      />
    );
  }
  if (selectedCopy) {
    return !saved.isPending && preferredProfile ? (
      <div className="ra-game-recovery">
        <p role="status">This copy is no longer ready to play. Check it again in Library.</p>
        <Link
          ref={onPrimaryAction}
          to="/library"
          search={{ q: selectedCopy.fileName }}
          state={{
            librarySelectedCopy: { id: selectedCopy.copyId, sha256: selectedCopy.sourceSha256 },
          }}
          className="text-button"
        >
          Check file in Library
        </Link>
      </div>
    ) : null;
  }
  if (lookup.isError) {
    return (
      <div className="ra-game-recovery">
        <p role="status">Could not find checked copies. {errorMessage(lookup.error)}</p>
        <Button
          ref={onPrimaryAction}
          type="button"
          variant="secondary"
          disabled={lookup.isFetching}
          focusableWhenDisabled
          onClick={() => {
            heading.current?.focus({ preventScroll: true });
            void lookup.refetch();
          }}
        >
          Retry copy lookup
        </Button>
      </div>
    );
  }
  if (!lookup.isSuccess) return null;
  const multiple = lookup.data.length > 1;
  return (
    <div className="ra-game-recovery">
      <p role="status">
        {multiple
          ? 'More than one checked copy can play this game.'
          : 'No checked copy is ready to play this game.'}
      </p>
      <Link ref={onPrimaryAction} to="/library" search={{}} className="text-button">
        {multiple ? 'Choose a copy in Library' : 'Check files in Library'}
      </Link>
    </div>
  );
}

function samePlayTarget(
  left: RetroArchPlayTarget | undefined,
  right: RetroArchPlayTarget | undefined,
) {
  return (
    left !== undefined &&
    right !== undefined &&
    left.copyId === right.copyId &&
    left.sourceSha256 === right.sourceSha256 &&
    left.pageGameId === right.pageGameId &&
    left.raHash === right.raHash &&
    left.system === right.system &&
    left.listingCaptureSha256 === right.listingCaptureSha256
  );
}

function profileForTarget(capabilities: RetroArchPlayCapabilities, target: RetroArchPlayTarget) {
  return retroArchPlayProfile(
    capabilities,
    target.system,
    target.system === 'game_boy' && target.listingCaptureSha256 !== undefined,
  );
}

type VerifiedPlayProps = Omit<Props, 'capabilities'> & {
  target: RetroArchPlayTarget;
  profile: NonNullable<ReturnType<typeof retroArchPlayProfile>>;
  onCopyRecoveryChange: ((target: RetroArchPlayTarget | null) => void) | undefined;
};

function GamePlayControls({
  gameId,
  clientId,
  service,
  heading,
  target,
  profile,
  allowStart,
  surface = 'game',
  onPrimaryAction,
  onCopyRecoveryChange,
}: VerifiedPlayProps & {
  allowStart: boolean;
}) {
  const label = useId();
  const Heading = surface === 'game' ? 'h2' : 'h3';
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
      <Heading id={label}>Play setup</Heading>
      <p>{target.fileName}</p>
      <RetroArchPlay
        clientId={clientId}
        service={service}
        {...target}
        profile={profile}
        surface={surface}
        onPrimaryAction={onPrimaryAction}
        onCopyRecoveryChange={onCopyRecoveryChange}
        expectedOwnerGameId={gameId}
        gameBoyColorRaw={target.system === 'game_boy' && target.listingCaptureSha256 !== undefined}
        allowStart={allowStart}
      />
    </section>
  );
}
