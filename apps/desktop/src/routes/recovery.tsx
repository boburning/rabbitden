import { createFileRoute } from '@tanstack/react-router';

import { WorkspaceRecovery } from '../screens/WorkspaceRecovery';

export const Route = createFileRoute('/recovery')({
  staticData: { pageTitle: 'Workspace recovery' },
  component: WorkspaceRecovery,
});
