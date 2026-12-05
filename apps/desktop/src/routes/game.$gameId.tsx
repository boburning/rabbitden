import { createFileRoute } from '@tanstack/react-router';

import { GameAchievementsScreen } from '../screens/GameAchievementsScreen';

export const Route = createFileRoute('/game/$gameId')({
  staticData: { pageTitle: 'Game achievements' },
  component: GameAchievementsScreen,
});
