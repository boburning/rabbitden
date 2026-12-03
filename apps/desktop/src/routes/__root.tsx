import { createRootRoute, Link } from '@tanstack/react-router';
import type { ErrorComponentProps } from '@tanstack/react-router';
import { App } from '../App';
import { RouteError } from '../components/RouteError';

function RootError(props: ErrorComponentProps) {
  return (
    <main className="main-content">
      <RouteError {...props} />
    </main>
  );
}

export const Route = createRootRoute({
  component: App,
  errorComponent: RootError,
  notFoundComponent: () => (
    <section className="no-results">
      <h1>That workspace isn’t here</h1>
      <p>Your local library is still available.</p>
      <Link to="/library" search={{}} className="button secondary">
        Open library
      </Link>
    </section>
  ),
});
