import { createFileRoute } from '@tanstack/react-router';

import { SessionScreen } from '../screens/SessionScreen';

export const Route = createFileRoute('/session')({
  staticData: { pageTitle: 'Session' },
  component: SessionScreen,
});
