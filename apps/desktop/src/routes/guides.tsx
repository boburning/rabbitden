import { createFileRoute } from '@tanstack/react-router';

import { OfficialGuidesScreen } from '../screens/OfficialGuidesScreen';

export const Route = createFileRoute('/guides')({
  staticData: { pageTitle: 'Guides' },
  validateSearch: (raw): { q?: string; guide?: string; from?: 'start' } => ({
    ...(typeof raw.q === 'string' || typeof raw.q === 'number' ? { q: String(raw.q) } : {}),
    ...('guide' in raw
      ? { guide: typeof raw.guide === 'string' && raw.guide ? raw.guide : 'unavailable' }
      : {}),
    ...(raw.from === 'start' && 'guide' in raw ? { from: 'start' } : {}),
  }),
  component: OfficialGuidesScreen,
});
