import { createFileRoute } from '@tanstack/react-router';

import { RetroAchievementsSetup } from '../screens/RetroAchievementsSetup';

export const Route = createFileRoute('/retroachievements')({
  staticData: { pageTitle: 'RetroAchievements' },
  component: RetroAchievementsSetup,
});
