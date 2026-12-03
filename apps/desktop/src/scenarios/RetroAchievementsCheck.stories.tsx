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
let readUnavailable = false;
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
      refreshRoot: async () => {
        readUnavailable = true;
        throw new Error('The registered folder could not be rescanned.');
      },
      retroAchievements: {
        read: async (copy, system) => {
          if (copy !== copyId || system !== systemId) {
            return {
              identity: { copyId: copy, systemId: system, observation: null, state: 'unobserved' },
              ownership: { state: 'hash_unavailable' },
            };
          }
          if (readUnavailable) throw new Error('The saved check read is unavailable.');
          return {
            identity: compatible,
            ownership: {
              state: 'matched',
              game: {
                gameId: 910000002,
                title: 'Synthetic Orbit Runner base game',
                publishedAchievements: 3,
                achievementsModifiedAt: null,
                iconPath: null,
                sourceUrl: 'https://retroachievements.org/API/API_GetGameList.php?i=7&h=1&o=0&c=1',
                capturedAt: observedAt,
                captureSha256: 'b'.repeat(64),
              },
            },
          };
        },
        check,
      },
    },
  },
  beforeEach: () => {
    checked = false;
    readUnavailable = false;
    check.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    const file = await canvas.findByRole('button', { name: 'View details for Orbit Runner.nes' });
    file.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText('Indexed RetroAchievements game 910000002')).toBeVisible();
    await expect(canvas.getByText('Public listing page 910000001')).toBeVisible();
    const [rescan] = await canvas.findAllByRole('button', { name: 'Rescan' });
    if (!rescan) throw new Error('The registered fixture folder is missing');
    await userEvent.click(rescan);
    await expect(await canvas.findByText(/Couldn’t read the saved check/)).toBeVisible();
    await expect(
      canvas.queryByText('Indexed RetroAchievements game 910000002'),
    ).not.toBeInTheDocument();
    await expect(canvas.queryByText('Public listing page 910000001')).not.toBeInTheDocument();
    const action = canvas.getByRole('button', { name: 'Check file' });
    action.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText('Listed as compatible')).toBeVisible();
    await expect(canvas.getByText('Synthetic Orbit Runner')).toBeVisible();
    await expect(
      canvas.getByText(/Couldn’t refresh the saved check. Showing the most recent result/),
    ).toBeVisible();
    await expect(
      canvas.queryByText('Indexed RetroAchievements game 910000002'),
    ).not.toBeInTheDocument();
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
