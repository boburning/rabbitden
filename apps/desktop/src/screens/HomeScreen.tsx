import { useMutationState, useQuery } from '@tanstack/react-query';
import { Link } from '@tanstack/react-router';
import { useRef } from 'react';

import { Button } from '@/components/ui/button';

import { RetroArchPlay } from '../components/RetroArchPlay';
import { useApplication } from '../lib/application-context';
import { errorMessage } from '../lib/errors';
import {
  capabilitiesQueryOptions,
  recentRetroArchPlayQueryOptions,
  retroArchPlayKey,
  retroArchPlayTargetFromRequest,
  type RetroArchSetupClient,
} from '../lib/library-queries';

export function HomeScreen() {
  const heading = useRef<HTMLHeadingElement>(null);
  const { client } = useApplication();
  const capabilities = useQuery(capabilitiesQueryOptions(client));
  const service = capabilities.data?.emulatorLaunch ? client.retroArchSetup : null;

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
          focusHeading={() => heading.current?.focus()}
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
  focusHeading,
}: {
  clientId: string;
  service: RetroArchSetupClient;
  focusHeading: () => void;
}) {
  const recent = useQuery(recentRetroArchPlayQueryOptions(clientId, service));
  const launch = useMutationState({
    filters: { mutationKey: retroArchPlayKey(clientId), status: 'pending' },
    select: (mutation) => retroArchPlayTargetFromRequest(mutation.state.variables),
  }).at(-1);
  const target = launch ?? recent.data;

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
              focusHeading();
              void recent.refetch();
            }}
          >
            Reload recent play
          </Button>
        </div>
      )}
      {target ? (
        <article className="home-play-copy">
          <h2>{target.fileName}</h2>
          <RetroArchPlay
            key={[target.copyId, target.sourceSha256, target.pageGameId].join(':')}
            clientId={clientId}
            service={service}
            copyId={target.copyId}
            fileName={target.fileName}
            sourceSha256={target.sourceSha256}
            pageGameId={target.pageGameId}
            raHash={target.raHash}
            surface="home"
          />
        </article>
      ) : recent.isPending ? (
        <p>Loading recent play…</p>
      ) : recent.isSuccess ? (
        <p>Play a checked game from Library to find it here.</p>
      ) : null}
      <LibraryLink />
    </>
  );
}

function LibraryLink() {
  return (
    <Link to="/library" search={{}} className="button secondary">
      Open Library
    </Link>
  );
}
