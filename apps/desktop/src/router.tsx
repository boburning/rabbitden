import { createHashHistory, createRouter } from '@tanstack/react-router';
import type { RouterHistory } from '@tanstack/react-router';

import { RouteError } from './components/RouteError';
import type { RetroArchPlayTarget } from './lib/library-queries';
import { parseApplicationSearch } from './lib/library-search';
import { routeTree } from './routeTree.gen';

/** Native packaging uses hashes; isolated component scenarios supply memory history. */
export function createApplicationRouter(history: RouterHistory = createHashHistory()) {
  return createRouter({
    routeTree,
    history,
    parseSearch: parseApplicationSearch,
    defaultPreload: false,
    defaultErrorComponent: RouteError,
  });
}

declare module '@tanstack/react-router' {
  interface HistoryState {
    gamePlayCopy?: RetroArchPlayTarget;
    retroArchLaunchOrigin?: 'home' | 'game' | 'library';
  }

  interface StaticDataRouteOption {
    pageTitle?: string;
  }

  interface Register {
    router: ReturnType<typeof createApplicationRouter>;
  }
}
