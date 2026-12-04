import { createFileRoute } from '@tanstack/react-router';

import { Roadmap } from '../components/Roadmap';

export const Route = createFileRoute('/roadmap')({
  staticData: { pageTitle: 'What’s next' },
  component: Roadmap,
});
