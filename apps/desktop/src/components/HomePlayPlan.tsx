import { useQuery } from '@tanstack/react-query';
import { Link } from '@tanstack/react-router';
import { useEffect, useLayoutEffect, useRef, useState, type RefObject } from 'react';

import { Button } from '@/components/ui/button';

import { ApplicationError, errorMessage } from '../lib/errors';
import { formatDate } from '../lib/format';
import {
  raSelectedProfileQueryOptions,
  type GameWrapUpsClient,
  type RaProfileClient,
} from '../lib/library-queries';

type Props = {
  clientId: string;
  gameId: number;
  profiles: RaProfileClient;
  wrapUps: GameWrapUpsClient | undefined;
};

export function HomePlayPlan({ clientId, gameId, profiles, wrapUps }: Props) {
  const plan = useRef<HTMLAnchorElement>(null);
  return (
    <div className="home-play-plan">
      <Link
        ref={plan}
        className="text-button"
        to="/game/$gameId"
        params={{ gameId: String(gameId) }}
        hash="game-play-plan"
      >
        View play plan
      </Link>
      {wrapUps && (
        <SelectedHomeWrapUp
          clientId={clientId}
          gameId={gameId}
          profiles={profiles}
          service={wrapUps}
          plan={plan}
        />
      )}
    </div>
  );
}

function SelectedHomeWrapUp({
  clientId,
  gameId,
  profiles,
  service,
  plan,
}: Omit<Props, 'wrapUps'> & {
  service: GameWrapUpsClient;
  plan: RefObject<HTMLAnchorElement | null>;
}) {
  const profile = useQuery({
    ...raSelectedProfileQueryOptions(clientId, profiles),
    refetchOnMount: 'always',
  });
  const { refetch } = profile;
  useEffect(() => {
    const refresh = () => void refetch({ cancelRefetch: false });
    window.addEventListener('focus', refresh);
    return () => window.removeEventListener('focus', refresh);
  }, [refetch]);

  if (profile.isFetching) return <p role="status">Checking the saved profile…</p>;
  if (profile.isError) {
    return (
      <div>
        <p role="status">Couldn’t read the saved profile. {errorMessage(profile.error)}</p>
        <Button
          type="button"
          size="sm"
          variant="secondary"
          onClick={() => {
            plan.current?.focus();
            void refetch();
          }}
        >
          Retry saved profile
        </Button>
      </div>
    );
  }
  if (!profile.data) return null;
  return (
    <HomeWrapUpDisclosure
      key={JSON.stringify([clientId, gameId, profile.data.accountUlid])}
      clientId={clientId}
      gameId={gameId}
      account={profile.data.accountUlid}
      service={service}
      plan={plan}
      reloadProfile={() => void profile.refetch()}
    />
  );
}

type HomeWrapUpScope = {
  clientId: string;
  gameId: number;
  account: string;
  service: GameWrapUpsClient;
  reloadProfile: () => void;
};

function HomeWrapUpDisclosure({
  plan,
  ...scope
}: HomeWrapUpScope & { plan: RefObject<HTMLAnchorElement | null> }) {
  const details = useRef<HTMLDetailsElement>(null);
  const summary = useRef<HTMLElement>(null);
  const [open, setOpen] = useState(false);
  useEffect(() => {
    const close = () => setOpen(false);
    window.addEventListener('blur', close);
    return () => window.removeEventListener('blur', close);
  }, []);
  useLayoutEffect(() => {
    const region = details.current;
    const fallback = plan.current;
    return () => {
      if (fallback?.isConnected && region?.contains(document.activeElement)) fallback.focus();
    };
  }, [plan]);

  return (
    <details ref={details} open={open} onToggle={(event) => setOpen(event.currentTarget.open)}>
      <summary ref={summary}>Read saved wrap-up</summary>
      {open && <HomeWrapUpContent {...scope} focusDisclosure={() => summary.current?.focus()} />}
    </details>
  );
}

function HomeWrapUpContent({
  clientId,
  gameId,
  account,
  service,
  reloadProfile,
  focusDisclosure,
}: HomeWrapUpScope & { focusDisclosure: () => void }) {
  const wrapUp = useQuery({
    queryKey: ['home-game-wrap-up', clientId, gameId, account],
    queryFn: async ({ signal }) => {
      const page = await service.page(gameId, account, null);
      const latest = page.entries[0];
      return latest && !signal.aborted ? service.read(gameId, account, latest.entryId) : null;
    },
    gcTime: 0,
    networkMode: 'always',
    retry: false,
  });
  const current = wrapUp.isSuccess && !wrapUp.isFetching ? wrapUp.data : undefined;
  const changed =
    wrapUp.error instanceof ApplicationError &&
    wrapUp.error.code === 'invalid_ra_account_identifier';

  return (
    <>
      {wrapUp.isFetching && <p role="status">Reading the latest wrap-up…</p>}
      {wrapUp.isError && (
        <>
          <p role="status">Couldn’t read the saved wrap-up. {errorMessage(wrapUp.error)}</p>
          <Button
            type="button"
            size="sm"
            variant="secondary"
            onClick={() => {
              focusDisclosure();
              if (changed) reloadProfile();
              else void wrapUp.refetch();
            }}
          >
            {changed ? 'Reload saved profile' : 'Retry wrap-up'}
          </Button>
        </>
      )}
      {current === null && <p>No wrap-up is available for this game and profile.</p>}
      {current && (
        <>
          <p>Saved {formatDate(current.savedAt)}</p>
          <dl className="ra-game-wrap-up-text">
            {current.leftOff && (
              <>
                <dt>Where I left off</dt>
                <dd>{current.leftOff}</dd>
              </>
            )}
            {current.nextStep && (
              <>
                <dt>My next step</dt>
                <dd>{current.nextStep}</dd>
              </>
            )}
          </dl>
        </>
      )}
    </>
  );
}
