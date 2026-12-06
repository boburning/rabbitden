import { createFileRoute } from '@tanstack/react-router';

import { EmulatorSetup } from '../screens/EmulatorSetup';

export const Route = createFileRoute('/emulators')({
  validateSearch: (search: Record<string, unknown>): { system?: 'game_boy' | 'super_nintendo' } =>
    search.system === 'game_boy' || search.system === 'super_nintendo'
      ? { system: search.system }
      : {},
  staticData: { pageTitle: 'Emulators' },
  component: EmulatorSetup,
});
