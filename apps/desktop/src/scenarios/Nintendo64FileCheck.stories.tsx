import type { RaIdentity } from '@rabbitden/contracts';
import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, fn, waitFor } from 'storybook/test';

import { createFixtureClient, type ApplicationClient } from '../lib/application-client';
import { NINTENDO_64_SYSTEM_ID } from '../lib/library-queries';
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
if (!original) throw new Error('The Nintendo 64 story needs a scanned file.');
const cartridges = (['z64', 'v64', 'n64'] as const).map((extension, index) => {
  const fileName = `Summit Run.${extension.toUpperCase()}`;
  return {
    ...original,
    id: `n64-${extension}`,
    extension,
    fileName,
    relativePath: fileName,
    path: `/example/Games/${fileName}`,
    sha256: String(index + 3).repeat(64),
  };
});
const fixture = createFixtureClient('raw-nintendo-64', { ...library, entries: cartridges }, true);
type RetroAchievementsClient = NonNullable<ApplicationClient['retroAchievements']>;
const identities = new Map<string, RaIdentity>();
const check = fn<RetroAchievementsClient['check']>(async (copyId, systemId) => {
  const file = cartridges.find((item) => item.id === copyId);
  if (!file || systemId !== NINTENDO_64_SYSTEM_ID) {
    return { probe: { copyId, systemId, result: { state: 'unsupported_format' } }, identity: null };
  }
  const observation = {
    raHash: 'c'.repeat(32),
    fileSha256: file.sha256,
    engineVersion: 'fixture',
    readerVersion: 'fixture',
    validatorVersion: 'fixture',
    observedAt: '2026-12-03T12:00:00Z',
  };
  const identity: RaIdentity = {
    copyId,
    systemId,
    observation,
    state: 'listed_compatible',
    listing: {
      title: 'Synthetic Summit Run',
      pageGameId: 910000002,
      sourceUrl: 'https://retroachievements.org/game/910000002/hashes',
      capturedAt: observation.observedAt,
      captureSha256: 'b'.repeat(64),
      labels: [],
    },
  };
  identities.set(copyId, identity);
  return { probe: { copyId, systemId, result: { state: 'computed', ...observation } }, identity };
});
const read = fn<RetroAchievementsClient['read']>(async (copyId, systemId) => {
  const identity = identities.get(copyId);
  return identity
    ? { identity, ownership: { state: 'unknown' } }
    : {
        identity: { copyId, systemId, state: 'unobserved', observation: null },
        ownership: { state: 'hash_unavailable' },
      };
});
const client: ApplicationClient = {
  ...fixture,
  environment: 'fixture',
  readCapabilities: async () => ({
    ...(await fixture.readCapabilities()),
    localInventory: true,
    raIdentification: true,
  }),
  retroAchievements: {
    check,
    read,
    readSavedGame: async () => null,
    readProgress: async () => null,
    readAchievementDates: unavailableAchievementDates,
    refreshProgress: async () => {},
  },
};

const readNativeCapabilities = fn<ApplicationClient['readCapabilities']>();
let confirmCapabilities: () => void;

export const ChecksThreeRawNintendo64ByteOrders: Story = {
  args: {
    client: {
      ...client,
      environment: 'native',
      readCapabilities: readNativeCapabilities,
    },
  },
  beforeEach: () => {
    identities.clear();
    check.mockClear();
    read.mockClear();
    readNativeCapabilities.mockReset();
    readNativeCapabilities.mockImplementation(async () => {
      await new Promise<void>((resolve) => {
        confirmCapabilities = resolve;
      });
      return client.readCapabilities();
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
        await expect(canvas.queryByRole('button', { name: 'Check file' })).not.toBeInTheDocument();
        confirmCapabilities();
      }
      await expect(
        await canvas.findByText(
          'Check this Nintendo 64 cartridge against saved RetroAchievements data.',
        ),
      ).toBeVisible();
      const action = await canvas.findByRole('button', { name: 'Check file' });
      await waitFor(() => expect(action).not.toHaveAttribute('aria-disabled', 'true'));
      action.focus();
      await userEvent.keyboard('{Enter}');
      await expect(await canvas.findByText('Listed as compatible')).toBeVisible();
      await expect(canvas.getByText('Synthetic Summit Run')).toBeVisible();
      await expect(read).toHaveBeenCalledWith(cartridge.id, NINTENDO_64_SYSTEM_ID);
      await expect(check).toHaveBeenLastCalledWith(cartridge.id, NINTENDO_64_SYSTEM_ID);
      await expect(action).toHaveFocus();
      await expect(
        canvas.queryByRole('combobox', { name: 'Cartridge system' }),
      ).not.toBeInTheDocument();
      await expect(canvas.queryByRole('button', { name: /^Play/ })).not.toBeInTheDocument();
      await expect(
        canvas.queryByRole('button', { name: /^Save separate/ }),
      ).not.toBeInTheDocument();
      await userEvent.click(canvas.getByRole('button', { name: 'Close file details' }));
    }
    await expect(read.mock.calls.every(([, systemId]) => systemId === NINTENDO_64_SYSTEM_ID)).toBe(
      true,
    );
  },
};

type Nintendo64Copy = NonNullable<ApplicationClient['verifiedNintendo64Copy']>;
const save = fn<Nintendo64Copy['save']>();
const open = fn<Nintendo64Copy['open']>();

export const SuggestsTheVerifiedByteOrderWhenSavingAgain: Story = {
  args: {
    client: {
      ...client,
      id: 'raw-nintendo-64-verified-copy',
      readCapabilities: async () => ({
        ...(await client.readCapabilities()),
        verifiedNintendo64Copy: true,
      }),
      verifiedNintendo64Copy: { save, open },
    },
  },
  beforeEach: () => {
    identities.clear();
    check.mockClear();
    read.mockClear();
    save.mockReset();
    save.mockResolvedValueOnce({ state: 'invalid_output_extension', expected: 'n64' });
    save.mockResolvedValueOnce(null);
    open.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Summit Run.V64' }),
    );
    const action = await canvas.findByRole('button', { name: 'Check file' });
    await waitFor(() => expect(action).not.toHaveAttribute('aria-disabled', 'true'));
    await userEvent.click(action);
    const saveCopy = await canvas.findByRole('button', { name: 'Save separate Nintendo 64 copy' });
    await userEvent.click(saveCopy);
    await expect(await canvas.findByText('Choose a filename ending in .n64.')).toBeVisible();
    await expect(save).toHaveBeenNthCalledWith(
      1,
      'n64-v64',
      '4'.repeat(64),
      910000002,
      'b'.repeat(64),
      'v64',
    );
    await userEvent.click(saveCopy);
    await expect(save).toHaveBeenNthCalledWith(
      2,
      'n64-v64',
      '4'.repeat(64),
      910000002,
      'b'.repeat(64),
      'n64',
    );
    await expect(
      canvas.queryByRole('button', { name: 'Open prepared copy' }),
    ).not.toBeInTheDocument();
    await expect(open).not.toHaveBeenCalled();
  },
};
