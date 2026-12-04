import { useMutationState, useQuery } from '@tanstack/react-query';
import { Link } from '@tanstack/react-router';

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
  const { client } = useApplication();
  const capabilities = useQuery(capabilitiesQueryOptions(client));
  const service = capabilities.data?.emulatorLaunch ? client.retroArchSetup : null;

  return (
    <section className="home-play">
      <h1 tabIndex={-1}>Home</h1>
      {service ? (
        <HomeRetroArchPlay key={client.id} clientId={client.id} service={service} />
      ) : (
        <LibraryLink />
      )}
    </section>
  );
}

function HomeRetroArchPlay({
  clientId,
  service,
}: {
  clientId: string;
  service: RetroArchSetupClient;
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
            onClick={() => void recent.refetch()}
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
