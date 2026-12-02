import { createFileRoute } from '@tanstack/react-router';
import { LibraryScreen } from '../screens/LibraryScreen';
import { validateLibrarySearch } from '../lib/library-search';

export const Route = createFileRoute('/library')({
  validateSearch: validateLibrarySearch,
  component: LibraryScreen,
});
