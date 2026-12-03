import type { Meta, StoryObj } from '@storybook/react-vite';
import type { RaIdentity } from '@rabbitden/contracts';
import { expect, fn } from 'storybook/test';
import type { ApplicationClient } from '../lib/application-client';
import { ApplicationScenario } from './ApplicationScenario';
import { createLibraryScenario } from './library-scenarios';

const meta = {
  component: ApplicationScenario,
  args: { scenario: 'offline' },
} satisfies Meta<typeof ApplicationScenario>;
export default meta;
type Story = StoryObj<typeof meta>;
type RetroAchievementsClient = NonNullable<ApplicationClient['retroAchievements']>;

const copyId = 'sample-2';
const systemId = 7;
const observedAt = '2026-12-03T12:00:00Z';
const observation = {
  raHash: 'e'.repeat(32),
  fileSha256: '2'.repeat(64),
  engineVersion: 'fixture',
  observedAt,
};
const compatible = {
  copyId,
  systemId,
  observation,
  state: 'listed_compatible',
  listing: {
    title: 'Synthetic Orbit Runner',
    pageGameId: 910000001,
    sourceUrl: 'https://retroachievements.org/game/910000001/hashes',
    capturedAt: observedAt,
    captureSha256: 'a'.repeat(64),
    labels: [],
  },
} satisfies RaIdentity;
let checked = false;
const check = fn<RetroAchievementsClient['check']>(async (copy, system) => {
  if (checked) {
    return {
      probe: { copyId: copy, systemId: system, result: { state: 'copy_changed' } },
      identity: null,
    };
  }
  checked = true;
  return {
    probe: {
      copyId: copy,
      systemId: system,
      result: {
        state: 'computed',
        raHash: observation.raHash,
        fileSha256: observation.fileSha256,
        engineVersion: observation.engineVersion,
      },
    },
    identity: compatible,
  };
});

export const SavedResultAndChangedFile: Story = {
  args: {
    client: {
      ...createLibraryScenario('offline'),
      retroAchievements: {
        read: async (copy, system) => {
          if (checked && copy === copyId) throw new Error('The saved check read is unavailable.');
          return { copyId: copy, systemId: system, observation: null, state: 'unobserved' };
        },
        check,
      },
    },
  },
  beforeEach: () => {
    checked = false;
    check.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    const file = await canvas.findByRole('button', { name: 'View details for Orbit Runner.nes' });
    file.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText('No saved file check')).toBeVisible();
    const action = canvas.getByRole('button', { name: 'Check file' });
    action.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText('Listed as compatible')).toBeVisible();
    await expect(canvas.getByText('Synthetic Orbit Runner')).toBeVisible();
    await expect(
      canvas.getByText(/Couldn’t refresh the saved check. Showing the most recent result/),
    ).toBeVisible();
    await expect(check).toHaveBeenCalledWith(copyId, systemId);
    await expect(action).toHaveFocus();
    await userEvent.keyboard('{Enter}');
    await expect(
      await canvas.findByText('File changed. Rescan its folder before checking again.'),
    ).toBeVisible();
    await expect(canvas.queryByText('Listed as compatible')).not.toBeInTheDocument();
    await expect(action).toHaveFocus();
  },
};
