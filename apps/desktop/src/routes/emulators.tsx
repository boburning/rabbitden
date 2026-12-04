import { createFileRoute } from '@tanstack/react-router';

import { EmulatorSetup } from '../screens/EmulatorSetup';

export const Route = createFileRoute('/emulators')({
  staticData: { pageTitle: 'Emulators' },
  component: EmulatorSetup,
});
