import type { RaIdentity } from '@rabbitden/contracts';
import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, fn, waitFor } from 'storybook/test';

import { createFixtureClient, type ApplicationClient } from '../lib/application-client';
import { MEGA_DRIVE_SYSTEM_ID } from '../lib/library-queries';
import { sampleLibrary } from '../lib/samples';
import { ApplicationScenario } from './ApplicationScenario';
import { unavailableAchievementDates } from './library-scenarios';

const meta = {
  component: ApplicationScenario,
  args: { scenario: 'offline' },
} satisfies Meta<typeof ApplicationScenario>;
export default meta;
type Story = StoryObj<typeof meta>;

const library = sampleLibrary();
const original = library.entries[0];
if (!original) throw new Error('The Mega Drive story needs a scanned file.');
const cartridges = ['md', 'gen'].map((extension) => {
  const fileName = `Seaside Harbor.${extension.toUpperCase()}`;
  return {
    ...original,
    id: `mega-drive-${extension}`,
    extension,
    fileName,
    relativePath: fileName,
    path: `/example/Games/${fileName}`,
  };
});
const fixture = createFixtureClient('raw-mega-drive', { ...library, entries: cartridges }, true);
type AchievementsClient = NonNullable<ApplicationClient['retroAchievements']>;
const saved = new Map<string, RaIdentity>();
const checkedAt = '2026-12-03T12:00:00Z';
const read = fn<AchievementsClient['read']>(async (copyId, systemId) => ({
  identity: saved.get(copyId) ?? { copyId, systemId, state: 'unobserved', observation: null },
  ownership: { state: 'hash_unavailable' },
}));
const check = fn<AchievementsClient['check']>(async (copyId, systemId) => {
  const file = cartridges.find((item) => item.id === copyId);
  if (!file || systemId !== MEGA_DRIVE_SYSTEM_ID) {
    return { probe: { copyId, systemId, result: { state: 'unsupported_format' } }, identity: null };
  }
  const observation = {
    raHash: '7f51582123b3a7766b99d24193d7f5c1',
    fileSha256: file.sha256,
    engineVersion: 'fixture',
    readerVersion: 'fixture',
    validatorVersion: 'fixture',
    observedAt: checkedAt,
  };
  const identity: RaIdentity = {
    copyId,
    systemId,
    observation,
    state: 'listed_compatible',
    listing: {
      title: 'Synthetic Seaside Harbor',
      pageGameId: 910000001,
      sourceUrl: 'https://retroachievements.org/game/910000001/hashes',
      capturedAt: checkedAt,
      captureSha256: 'b'.repeat(64),
      labels: [],
    },
  };
  saved.set(copyId, identity);
  return { probe: { copyId, systemId, result: { state: 'computed', ...observation } }, identity };
});

let releaseDesktopCapability: () => void;
const readCapabilities = fn<ApplicationClient['readCapabilities']>();
const client: ApplicationClient = {
  ...fixture,
  environment: 'native',
  readCapabilities,
  retroAchievements: {
    check,
    read,
    readSavedGame: async () => null,
    readProgress: async () => null,
    readAchievementDates: unavailableAchievementDates,
    refreshProgress: async () => {},
  },
};

export const ChecksRawMegaDriveAndGenesisCartridges: Story = {
  args: { client },
  beforeEach: () => {
    saved.clear();
    read.mockClear();
    check.mockClear();
    readCapabilities.mockReset();
    readCapabilities.mockImplementation(async () => {
      await new Promise<void>((resolve) => {
        releaseDesktopCapability = resolve;
      });
      return {
        ...(await fixture.readCapabilities()),
        localInventory: true,
        raIdentification: true,
      };
    });
  },
  play: async ({ canvas, userEvent }) => {
    for (const [index, cartridge] of cartridges.entries()) {
      await userEvent.click(
        await canvas.findByRole('button', { name: `View details for ${cartridge.fileName}` }),
      );
      if (index === 0) {
        await expect(await canvas.findByText('Opening file check…')).toBeVisible();
        await expect(read).not.toHaveBeenCalled();
        await expect(check).not.toHaveBeenCalled();
        releaseDesktopCapability();
      }
      const action = await canvas.findByRole('button', { name: 'Check file' });
      await waitFor(() => expect(action).not.toHaveAttribute('aria-disabled', 'true'));
      action.focus();
      await userEvent.keyboard('{Enter}');
      await expect(await canvas.findByText('Listed as compatible')).toBeVisible();
      await expect(canvas.getByText('Synthetic Seaside Harbor')).toBeVisible();
      await expect(read).toHaveBeenCalledWith(cartridge.id, MEGA_DRIVE_SYSTEM_ID);
      await expect(check).toHaveBeenLastCalledWith(cartridge.id, MEGA_DRIVE_SYSTEM_ID);
      await expect(action).toHaveFocus();
      await expect(
        canvas.queryByRole('button', { name: /^Play|^Save separate/ }),
      ).not.toBeInTheDocument();
      await userEvent.click(canvas.getByRole('button', { name: 'Close file details' }));
    }
    await expect(read.mock.calls.every(([, systemId]) => systemId === MEGA_DRIVE_SYSTEM_ID)).toBe(
      true,
    );
  },
};
