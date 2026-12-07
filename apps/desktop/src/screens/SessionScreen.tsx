import { useQuery } from '@tanstack/react-query';
import { Link } from '@tanstack/react-router';
import { useCallback, useRef } from 'react';

import { useApplication } from '../lib/application-context';
import { capabilitiesQueryOptions, useActiveRetroArchLaunch } from '../lib/library-queries';

type Launch = NonNullable<ReturnType<typeof useActiveRetroArchLaunch>>;

function saveChoice({ session, hasSavedStart }: Launch) {
  switch (session) {
    case 'record_checkpoint':
      return hasSavedStart
        ? 'Continue and keep a new checkpoint'
        : 'Start fresh and keep a checkpoint';
    case 'record_local_save':
      return hasSavedStart
        ? 'Play from a cartridge save and keep a new one'
        : 'Start fresh and keep a cartridge save';
    case 'temporary_play':
      return 'Temporary play';
    case undefined:
      return 'Unavailable';
  }
}

export function SessionScreen() {
  const { client } = useApplication();
  const capabilities = useQuery(capabilitiesQueryOptions(client));
  const launch = useActiveRetroArchLaunch(client.id, capabilities.data);
  const heading = useRef<HTMLHeadingElement>(null);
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
        {launch
          ? 'A RetroArch launch is in progress.'
          : capabilities.isPending
            ? 'Checking for a current session…'
            : capabilities.isError
              ? 'Could not check for a current session.'
              : 'No current RetroArch session.'}
      </p>
      {launch && (
        <article ref={requestRef} className="session-launch">
          <h2>Launch request</h2>
          <dl className="detail-facts">
            <div>
              <dt>Copy</dt>
              <dd>
                {launch.target.fileName}
                <details className="session-copy-details">
                  <summary>Copy details</summary>
                  <dl className="detail-facts">
                    <div>
                      <dt>Copy ID</dt>
                      <dd>{launch.target.copyId}</dd>
                    </div>
                    <div>
                      <dt>File fingerprint (SHA-256)</dt>
                      <dd className="fingerprint">{launch.target.sourceSha256}</dd>
                    </div>
                  </dl>
                </details>
              </dd>
            </div>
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
            <div>
              <dt>Save choice</dt>
              <dd>{saveChoice(launch)}</dd>
            </div>
          </dl>
          <p>Emulator and RetroAchievements observations are unavailable here.</p>
        </article>
      )}
      <Link className="text-button" to="/home">
        Return to Home
      </Link>
    </section>
  );
}
