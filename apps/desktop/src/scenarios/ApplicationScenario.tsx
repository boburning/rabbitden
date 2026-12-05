import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { createMemoryHistory, RouterProvider } from '@tanstack/react-router';
import type { RouterHistory } from '@tanstack/react-router';
import { useEffect, useState } from 'react';

import type { ApplicationClient } from '../lib/application-client';
import { ApplicationClientContext } from '../lib/client-context';
import { createApplicationRouter } from '../router';
import { createLibraryScenario } from './library-scenarios';
import type { LibraryScenario } from './library-scenarios';

interface Props {
  scenario: LibraryScenario;
  client?: ApplicationClient;
  initialEntry?: string;
  history?: RouterHistory;
}

export function ApplicationScenario(props: Props) {
  return (
    <ScenarioRuntime key={`${props.scenario}:${props.initialEntry ?? '/library'}`} {...props} />
  );
}

function ScenarioRuntime({ scenario, client, initialEntry = '/library', history }: Props) {
  const [runtime] = useState(() => ({
    client: client ?? createLibraryScenario(scenario),
    queryClient: new QueryClient(),
    router: createApplicationRouter(
      history ?? createMemoryHistory({ initialEntries: [initialEntry] }),
    ),
  }));
  useEffect(() => () => runtime.queryClient.clear(), [runtime]);
  return (
    <ApplicationClientContext value={runtime.client}>
      <QueryClientProvider client={runtime.queryClient}>
        <RouterProvider router={runtime.router} />
      </QueryClientProvider>
    </ApplicationClientContext>
  );
}
