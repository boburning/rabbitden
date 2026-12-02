import { QueryClient } from '@tanstack/react-query';

export function createApplicationQueryClient() {
  return new QueryClient({
    defaultOptions: {
      // Query options own local read policy; remote reads retain Query's recovery defaults.
      mutations: { retry: false },
    },
  });
}
