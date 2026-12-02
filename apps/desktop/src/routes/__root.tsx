import { createRootRoute, Link } from '@tanstack/react-router';
import { App } from '../App';

export const Route = createRootRoute({
  component: App,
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
