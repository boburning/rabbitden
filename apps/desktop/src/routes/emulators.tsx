import { createFileRoute } from '@tanstack/react-router';

import type { RetroArchSetupSystem } from '../lib/library-queries';
import { EmulatorSetup } from '../screens/EmulatorSetup';

export const Route = createFileRoute('/emulators')({
  validateSearch: (
    search: Record<string, unknown>,
  ): { system?: Exclude<RetroArchSetupSystem, 'nes_famicom'> } =>
    search.system === 'game_boy' ||
    search.system === 'super_nintendo' ||
    search.system === 'game_boy_advance'
      ? { system: search.system }
      : {},
  staticData: { pageTitle: 'Emulators' },
  component: EmulatorSetup,
});
