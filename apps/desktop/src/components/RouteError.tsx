import { Link, useRouter } from '@tanstack/react-router';
import type { ErrorComponentProps } from '@tanstack/react-router';
import { AlertCircle } from 'lucide-react';
import { useState } from 'react';

import { Button } from './ui/button';

export function RootRouteError(props: ErrorComponentProps) {
  return (
    <main className="main-content">
      <RouteError {...props} />
    </main>
  );
}

/** This fallback also works when the application provider itself could not render. */
export function RouteError({ reset }: ErrorComponentProps) {
  const router = useRouter();
  const [retryState, setRetryState] = useState<'idle' | 'retrying' | 'failed'>('idle');

  async function retry() {
    if (retryState === 'retrying') return;
    setRetryState('retrying');
    try {
      // Invalidate reruns failed loaders; reset also retries a caught render error.
      await router.invalidate();
      setRetryState('idle');
      reset();
    } catch {
      setRetryState('failed');
    }
  }

  return (
    <section className="no-results route-error" role="alert">
      <AlertCircle size={32} />
      <h1 tabIndex={-1}>Couldn’t open this page</h1>
      <p>
        {retryState === 'failed'
          ? 'The page still could not be opened. Try again or return to your library.'
          : 'Try opening this page again, or return to your library.'}
      </p>
      <div className="recovery-actions">
        <Button onClick={() => void retry()} disabled={retryState === 'retrying'}>
          {retryState === 'retrying' ? 'Trying again…' : 'Try again'}
        </Button>
        <Link to="/library" search={{}} className="button secondary">
          Open library
        </Link>
      </div>
    </section>
  );
}
