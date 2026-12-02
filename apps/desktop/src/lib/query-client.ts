import { QueryClient } from '@tanstack/react-query';

export function createApplicationQueryClient() {
  return new QueryClient({
    defaultOptions: {
      // Local operations select networkMode themselves; future remote queries retain normal semantics.
      queries: { retry: false, refetchOnWindowFocus: true, refetchOnReconnect: false },
      mutations: { retry: false },
    },
  });
}
