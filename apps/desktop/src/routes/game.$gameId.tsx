import { createFileRoute } from '@tanstack/react-router';

import { publicId } from '../lib/discover-search';
import { GameAchievementsScreen } from '../screens/GameAchievementsScreen';

type GameSearch = { set?: number | null; achievementFilter?: 'casual_to_hardcore' };

export const Route = createFileRoute('/game/$gameId')({
  staticData: { pageTitle: 'Game' },
  validateSearch: (raw: Record<string, unknown>): GameSearch => {
    const search: GameSearch = {};
    if (raw.set !== undefined) search.set = publicId(raw.set) ?? null;
    if (raw.achievementFilter === 'casual_to_hardcore') {
      search.achievementFilter = 'casual_to_hardcore';
    }
    return search;
  },
  component: GameAchievementsScreen,
});
