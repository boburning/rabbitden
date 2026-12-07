import { useQuery } from '@tanstack/react-query';
import { Link, useLocation, useRouter } from '@tanstack/react-router';
import { useCallback, useRef } from 'react';

import { RetroArchRequestDetails } from '../components/RetroArchRequestDetails';
import { Button } from '../components/ui/button';
import { useApplication } from '../lib/application-context';
import {
  capabilitiesQueryOptions,
  useActiveRetroArchLaunch,
  useRetroArchWindow,
} from '../lib/library-queries';

const launchOrigins = { home: 'Home', game: 'Game', library: 'Library' } as const;

export function SessionScreen() {
  const router = useRouter();
  const origin = useLocation({ select: ({ state }) => state.retroArchLaunchOrigin });
  const backTo = origin && router.history.canGoBack() ? launchOrigins[origin] : undefined;
  const { client, retroArchActivity } = useApplication();
  const capabilities = useQuery(capabilitiesQueryOptions(client));
  const { launch, current } = useActiveRetroArchLaunch(
    client.id,
    capabilities.data,
    retroArchActivity,
  );
  const windowScope =
    capabilities.isSuccess && capabilities.data.emulatorLaunch && !current.isError
      ? (launch?.target ?? null)
      : null;
  const retroArchWindow = useRetroArchWindow(client.id, client.retroArchSetup, windowScope);
  const heading = useRef<HTMLHeadingElement>(null);
  const retryRef = useCallback((button: HTMLButtonElement | null) => {
    if (!button) return;
    return () => {
      if (document.activeElement === button) heading.current?.focus();
    };
  }, []);
  const windowActionRef = useCallback((button: HTMLButtonElement | null) => {
    if (!button) return;
    return () => {
      if (document.activeElement === button) heading.current?.focus();
    };
  }, []);
  const requestRef = useCallback((article: HTMLElement | null) => {
    if (!article) return;
    return () => {
      if (article.contains(document.activeElement)) heading.current?.focus();
    };
  }, []);

  return (
    <section className="session-page">
      <h1 ref={heading} tabIndex={-1}>
        Session
      </h1>
      <p role="status">
        {capabilities.isError || current.isError
          ? 'Could not check for a current session.'
          : current.data?.state === 'preparing'
            ? 'Preparing the RetroArch launch.'
            : launch
              ? 'A RetroArch launch is in progress.'
              : capabilities.isPending || (client.retroArchSetup !== null && current.isPending)
                ? 'Checking for a current session…'
                : 'No current RetroArch session.'}
      </p>
      {current.isError && (
        <Button ref={retryRef} variant="secondary" onClick={() => void current.refetch()}>
          Check current session again
        </Button>
      )}
      {backTo && (
        <Button type="button" variant="link" onClick={() => router.history.back()}>
          Back to {backTo}
        </Button>
      )}
      {launch && (
        <article ref={requestRef} className="session-launch">
          <h2>{current.isError ? 'Last checked launch request' : 'Launch request'}</h2>
          {retroArchWindow.canReturn && (
            <Button
              ref={windowActionRef}
              type="button"
              disabled={retroArchWindow.returning}
              focusableWhenDisabled
              onClick={retroArchWindow.returnToWindow}
            >
              Show RetroArch window
            </Button>
          )}
          <div role="status">{retroArchWindow.feedback ?? retroArchWindow.readError}</div>
          <RetroArchRequestDetails
            {...launch.target}
            session={launch.session}
            inputSnapshotId={launch.inputSnapshotId}
            savedStartAt={launch.savedStartAt}
            setup={launch.setup}
          />
          <dl className="detail-facts">
            <div>
              <dt>Saved game at launch</dt>
              <dd>
                {typeof launch.ownerGameId === 'number' ? (
                  <Link
                    className="text-button"
                    to="/game/$gameId"
                    params={{ gameId: String(launch.ownerGameId) }}
                  >
                    Open Game {launch.ownerGameId}
                  </Link>
                ) : launch.ownerGameId === null ? (
                  'No saved game match'
                ) : (
                  'Unavailable'
                )}
              </dd>
            </div>
          </dl>
          <p>Emulator and RetroAchievements observations are unavailable here.</p>
        </article>
      )}
      {!backTo && (
        <Link className="text-button" to="/home">
          Return to Home
        </Link>
      )}
    </section>
  );
}
