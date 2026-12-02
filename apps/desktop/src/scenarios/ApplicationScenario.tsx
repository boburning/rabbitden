import { useEffect, useState } from 'react';
import { QueryClientProvider } from '@tanstack/react-query';
import { createMemoryHistory, RouterProvider } from '@tanstack/react-router';
import { ApplicationClientProvider } from '../lib/client-context';
import { createApplicationQueryClient } from '../lib/query-client';
import { createApplicationRouter } from '../router';
import { createLibraryScenario } from './library-scenarios';
import type { LibraryScenario } from './library-scenarios';

export function ApplicationScenario({ scenario }: { scenario: LibraryScenario }) {
  return <ScenarioRuntime key={scenario} scenario={scenario} />;
}

function ScenarioRuntime({ scenario }: { scenario: LibraryScenario }) {
  const [runtime] = useState(() => ({
    client: createLibraryScenario(scenario),
    queryClient: createApplicationQueryClient(),
    router: createApplicationRouter(createMemoryHistory({ initialEntries: ['/library'] })),
  }));
  useEffect(() => () => runtime.queryClient.clear(), [runtime]);
  return (
    <ApplicationClientProvider value={runtime.client}>
      <QueryClientProvider client={runtime.queryClient}>
        <RouterProvider router={runtime.router} />
      </QueryClientProvider>
    </ApplicationClientProvider>
  );
}
