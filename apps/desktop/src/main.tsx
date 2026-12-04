import { QueryClientProvider } from '@tanstack/react-query';
import { RouterProvider } from '@tanstack/react-router';
import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';

import { createApplicationQueryClient } from './lib/query-client';
import { createApplicationRouter } from './router';

import './styles.css';

const element = document.getElementById('root');
if (!element) throw new Error('RAbbitDen could not find its application root.');
const queryClient = createApplicationQueryClient();
const router = createApplicationRouter();
createRoot(element).render(
  <StrictMode>
    <QueryClientProvider client={queryClient}>
      <RouterProvider router={router} />
    </QueryClientProvider>
  </StrictMode>,
);
