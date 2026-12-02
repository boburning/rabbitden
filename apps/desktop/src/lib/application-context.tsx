import { createContext, useContext } from 'react';
import type { ApplicationClient } from './application-client';
import type { useLibraryData } from './library-queries';

export interface ApplicationContextValue {
  client: ApplicationClient;
  data: ReturnType<typeof useLibraryData>;
  addFolder: () => Promise<void>;
  scanFolder: (path: string) => Promise<void>;
  refresh: () => Promise<void>;
  exploreSamples: () => void;
  showLastScan: () => void;
}

export const ApplicationContext = createContext<ApplicationContextValue | null>(null);

export function useApplication() {
  const context = useContext(ApplicationContext);
  if (!context) throw new Error('RAbbitDen views must be inside the application provider.');
  return context;
}
