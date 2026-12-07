import { createFileRoute } from '@tanstack/react-router';

import { OfficialGuidesScreen } from '../screens/OfficialGuidesScreen';

export const Route = createFileRoute('/guides')({
  staticData: { pageTitle: 'Guides' },
  validateSearch: (raw): { q?: string; guide?: string } => ({
    ...(typeof raw.q === 'string' || typeof raw.q === 'number' ? { q: String(raw.q) } : {}),
    ...('guide' in raw
      ? { guide: typeof raw.guide === 'string' && raw.guide ? raw.guide : 'unavailable' }
      : {}),
  }),
  component: OfficialGuidesScreen,
});
