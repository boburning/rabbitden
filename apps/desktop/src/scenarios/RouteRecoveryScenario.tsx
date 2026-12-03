import { useState } from 'react';
import {
  createMemoryHistory,
  createRootRoute,
  createRoute,
  createRouter,
  Outlet,
  RouterProvider,
} from '@tanstack/react-router';
import { RouteError } from '../components/RouteError';

type FailureKind = 'loader' | 'render';

/** Exercise the real fallback with isolated synthetic routes and no native operations. */
export function RouteRecoveryScenario({ failure }: { failure: FailureKind }) {
  return <RecoveryRuntime key={failure} failure={failure} />;
}

function RecoveryRuntime({ failure }: { failure: FailureKind }) {
  const [router] = useState(() => {
    let attempts = 0;
    const root = createRootRoute({ component: ScenarioLayout });
    const failedRoute = createRoute({
      getParentRoute: () => root,
      path: '/failure',
      loader: () => {
        attempts += 1;
        if (failure === 'loader' && attempts === 1)
          throw new Error('Synthetic route load failure.');
        return { failRendering: failure === 'render' && attempts <= 2 };
      },
      component: FailedWorkspace,
    });
    const library = createRoute({
      getParentRoute: () => root,
      path: '/library',
      component: RecoveryDestination,
    });

    function FailedWorkspace() {
      const { failRendering } = failedRoute.useLoaderData();
      if (failRendering) throw new Error('Synthetic workspace render failure.');
      return <h1>Workspace recovered</h1>;
    }

    return createRouter({
      routeTree: root.addChildren([failedRoute, library]),
      history: createMemoryHistory({ initialEntries: ['/failure'] }),
      defaultErrorComponent: RouteError,
      defaultPreload: false,
    });
  });
  return <RouterProvider router={router} />;
}

function ScenarioLayout() {
  return (
    <main className="main-content">
      <Outlet />
    </main>
  );
}

function RecoveryDestination() {
  return <h1>Library recovery destination</h1>;
}
