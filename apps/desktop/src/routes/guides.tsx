import { createFileRoute } from '@tanstack/react-router';

import { guideTopicFromSearch, type GuideTopic } from '../lib/official-guides';
import { OfficialGuidesScreen } from '../screens/OfficialGuidesScreen';

export const Route = createFileRoute('/guides')({
  staticData: { pageTitle: 'Guides' },
  validateSearch: (
    raw,
  ): {
    q?: string | undefined;
    guide?: string;
    from?: 'start';
    topic?: GuideTopic | undefined;
  } => ({
    q: typeof raw.q === 'string' || typeof raw.q === 'number' ? String(raw.q) : undefined,
    topic: guideTopicFromSearch(raw.topic),
    ...('guide' in raw
      ? { guide: typeof raw.guide === 'string' && raw.guide ? raw.guide : 'unavailable' }
      : {}),
    ...(raw.from === 'start' && 'guide' in raw ? { from: 'start' } : {}),
  }),
  component: OfficialGuidesScreen,
});
