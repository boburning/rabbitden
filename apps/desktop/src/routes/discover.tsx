import { createFileRoute } from '@tanstack/react-router';

import { validateDiscoverSearch } from '../lib/discover-search';
import { DiscoverScreen } from '../screens/DiscoverScreen';

export const Route = createFileRoute('/discover')({
  staticData: { pageTitle: 'Discover' },
  validateSearch: validateDiscoverSearch,
  component: DiscoverScreen,
});
