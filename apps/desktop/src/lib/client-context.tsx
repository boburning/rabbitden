import { createContext, useContext } from 'react';
import type { ApplicationClient } from './application-client';
import { defaultClient } from './application-client';

/** Production and component scenarios inject the same typed application boundary. */
export const ApplicationClientContext = createContext<ApplicationClient>(defaultClient);
export const ApplicationClientProvider = ApplicationClientContext.Provider;
export const useApplicationClient = () => useContext(ApplicationClientContext);
