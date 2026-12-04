import { createRootRoute, Link } from '@tanstack/react-router';

import { App } from '../App';
import { RootRouteError } from '../components/RouteError';

export const Route = createRootRoute({
  component: App,
  errorComponent: RootRouteError,
  notFoundComponent: () => (
    <section className="no-results">
      <h1 tabIndex={-1}>Page not found</h1>
      <p>Use the navigation or return to your library.</p>
      <Link to="/library" search={{}} className="button secondary">
        Open library
      </Link>
    </section>
  ),
});
