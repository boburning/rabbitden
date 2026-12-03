import { createHashHistory, createRouter } from '@tanstack/react-router';
import type { RouterHistory } from '@tanstack/react-router';
import { routeTree } from './routeTree.gen';
import { RouteError } from './components/RouteError';

/** Native packaging uses hashes; isolated component scenarios supply memory history. */
export function createApplicationRouter(history: RouterHistory = createHashHistory()) {
  return createRouter({
    routeTree,
    history,
    defaultPreload: false,
    defaultErrorComponent: RouteError,
  });
}

declare module '@tanstack/react-router' {
  interface StaticDataRouteOption {
    pageTitle?: string;
  }

  interface Register {
    router: ReturnType<typeof createApplicationRouter>;
  }
}
