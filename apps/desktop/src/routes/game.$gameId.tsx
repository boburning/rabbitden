import { createFileRoute } from '@tanstack/react-router';

import { PublicGameScreen } from '../screens/DiscoverScreen';

export const Route = createFileRoute('/game/$gameId')({
  staticData: { pageTitle: 'Game' },
  component: PublicGameScreen,
});
