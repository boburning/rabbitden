import { createFileRoute } from '@tanstack/react-router';

import { EmulatorSetup } from '../screens/EmulatorSetup';

export const Route = createFileRoute('/emulators')({
  validateSearch: (search: Record<string, unknown>): { system?: 'game_boy' } =>
    search.system === 'game_boy' ? { system: 'game_boy' } : {},
  staticData: { pageTitle: 'Emulators' },
  component: EmulatorSetup,
});
