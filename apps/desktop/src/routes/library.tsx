import { createFileRoute } from '@tanstack/react-router';
import { LibraryScreen } from '../screens/LibraryScreen';
import { validateLibrarySearch } from '../lib/library-search';

export const Route = createFileRoute('/library')({
  staticData: { pageTitle: 'Library' },
  validateSearch: validateLibrarySearch,
  component: LibraryScreen,
});
