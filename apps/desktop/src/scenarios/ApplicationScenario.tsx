import { QueryClientProvider } from '@tanstack/react-query';
import { createMemoryHistory, RouterProvider } from '@tanstack/react-router';
import { useEffect, useState } from 'react';

import type { ApplicationClient } from '../lib/application-client';
import { ApplicationClientProvider } from '../lib/client-provider';
import { createApplicationQueryClient } from '../lib/query-client';
import { createApplicationRouter } from '../router';
import { createLibraryScenario } from './library-scenarios';
import type { LibraryScenario } from './library-scenarios';

interface Props {
  scenario: LibraryScenario;
  client?: ApplicationClient;
  initialEntry?: string;
}

export function ApplicationScenario(props: Props) {
  return (
    <ScenarioRuntime key={`${props.scenario}:${props.initialEntry ?? '/library'}`} {...props} />
  );
}

function ScenarioRuntime({ scenario, client, initialEntry = '/library' }: Props) {
  const [runtime] = useState(() => ({
    client: client ?? createLibraryScenario(scenario),
    queryClient: createApplicationQueryClient(),
    router: createApplicationRouter(createMemoryHistory({ initialEntries: [initialEntry] })),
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
