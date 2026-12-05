import { createFileRoute } from '@tanstack/react-router';

import { publicId } from '../lib/discover-search';
import { GameAchievementsScreen } from '../screens/GameAchievementsScreen';

export const Route = createFileRoute('/game/$gameId')({
  staticData: { pageTitle: 'Game' },
  validateSearch: (raw: Record<string, unknown>): { set?: number | null } =>
    raw.set === undefined ? {} : { set: publicId(raw.set) ?? null },
  component: GameAchievementsScreen,
});
