import type { Meta, StoryObj } from '@storybook/react-vite';

import { createFixtureClient, type ApplicationClient } from '../lib/application-client';
import { emptyLibrary } from '../lib/library-state';
import { ApplicationScenario } from './ApplicationScenario';

const base = createFixtureClient('measurement-android-paging', emptyLibrary);
const rootId = 'measurement-android-folder';
const fileCount = 1000;
const pageSize = 50;

const client = {
  ...base,
  environment: 'fixture',
  readCapabilities: async () => ({
    ...(await base.readCapabilities()),
    localInventory: false,
    androidLibrary: true,
  }),
  androidInventory: {
    folders: async () => [
      { id: rootId, displayName: 'Paging measurement', completedAt: '2026-12-04T12:00:00Z' },
    ],
    folderAccess: async () => true,
    pickFolder: async () => null,
    files: async (folderId: string, cursor: string | null) => {
      const start = cursor === null ? 0 : Number(cursor);
      if (
        folderId !== rootId ||
        !Number.isInteger(start) ||
        start < 0 ||
        start >= fileCount ||
        start % pageSize !== 0
      )
        throw new Error('Invalid measurement page.');

      // Generate only the requested page. No mock-call history or full file array
      // should keep earlier page records alive in the measured renderer.
      return {
        files: Array.from({ length: pageSize }, (_, offset) => {
          const id = start + offset + 1;
          return {
            documentId: [id],
            displayName: `Paging file ${String(id).padStart(4, '0')}.nes`,
            declaredSize: '16384',
          };
        }),
        nextCursor: start + pageSize < fileCount ? String(start + pageSize) : null,
      };
    },
  },
} satisfies ApplicationClient;

const meta = {
  component: ApplicationScenario,
  args: { scenario: 'offline', client },
  // This fixture is driven only by the opt-in Node diagnostic. Its traversal and
  // heap sampling do not become a recurring Storybook benchmark gate.
  tags: ['!test'],
} satisfies Meta<typeof ApplicationScenario>;
export default meta;
type Story = StoryObj<typeof meta>;

export const OneThousandFiles: Story = {};
