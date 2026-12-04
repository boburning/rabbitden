import { createFileRoute } from '@tanstack/react-router';

import { HomeScreen } from '../screens/HomeScreen';

export const Route = createFileRoute('/home')({
  staticData: { pageTitle: 'Home' },
  component: HomeScreen,
});
