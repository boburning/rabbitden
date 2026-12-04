import { createFileRoute } from '@tanstack/react-router';

import { validateLibrarySearch } from '../lib/library-search';
import { LibraryScreen } from '../screens/LibraryScreen';

export const Route = createFileRoute('/library')({
  staticData: { pageTitle: 'Library' },
  validateSearch: validateLibrarySearch,
  component: LibraryScreen,
});
