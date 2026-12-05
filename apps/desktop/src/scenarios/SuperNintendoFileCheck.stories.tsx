import type { RaIdentity } from '@rabbitden/contracts';
import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, fn, waitFor } from 'storybook/test';

import { createFixtureClient, type ApplicationClient } from '../lib/application-client';
import { SUPER_NINTENDO_SYSTEM_ID } from '../lib/library-queries';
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
if (!original) throw new Error('The Super Nintendo story needs a scanned file.');
const cartridges = (['sfc', 'smc'] as const).map((extension, index) => {
  const fileName = `Orchard World.${extension.toUpperCase()}`;
  return {
    ...original,
    id: `snes-${extension}`,
    extension,
    fileName,
    relativePath: fileName,
    path: `/example/Games/${fileName}`,
    sha256: String(index + 3).repeat(64),
  };
});
const fixture = createFixtureClient(
  'raw-super-nintendo',
  { ...library, entries: cartridges },
  true,
);
type RetroAchievementsClient = NonNullable<ApplicationClient['retroAchievements']>;
const identities = new Map<string, RaIdentity>();
const check = fn<RetroAchievementsClient['check']>(async (copyId, systemId) => {
  const file = cartridges.find((item) => item.id === copyId);
  if (!file || systemId !== SUPER_NINTENDO_SYSTEM_ID) {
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
      title: 'Synthetic Orchard World',
      pageGameId: 910000003,
      sourceUrl: 'https://retroachievements.org/game/910000003/hashes',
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

export const ChecksBothRawSuperNintendoExtensions: Story = {
  args: { client },
  beforeEach: () => {
    identities.clear();
    check.mockClear();
    read.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    for (const cartridge of cartridges) {
      await userEvent.click(
        await canvas.findByRole('button', { name: `View details for ${cartridge.fileName}` }),
      );
      await expect(
        canvas.getByText(
          'Check this Super Nintendo cartridge against saved RetroAchievements data.',
        ),
      ).toBeVisible();
      const action = await canvas.findByRole('button', { name: 'Check file' });
      action.focus();
      await userEvent.keyboard('{Enter}');
      await expect(await canvas.findByText('Listed as compatible')).toBeVisible();
      await expect(canvas.getByText('Synthetic Orchard World')).toBeVisible();
      await expect(check).toHaveBeenLastCalledWith(cartridge.id, SUPER_NINTENDO_SYSTEM_ID);
      await expect(action).toHaveFocus();
      await expect(canvas.queryByRole('button', { name: /^Play/ })).not.toBeInTheDocument();
      await expect(
        canvas.queryByRole('button', { name: /^Save separate/ }),
      ).not.toBeInTheDocument();
      await userEvent.click(canvas.getByRole('button', { name: 'Close file details' }));
    }
  },
};

let confirmCapabilities: () => void;
const readNativeCapabilities = fn<ApplicationClient['readCapabilities']>();

export const WaitsForNativeDesktopCapabilityBeforeReadingTheCheck: Story = {
  args: {
    client: {
      ...client,
      id: 'raw-super-nintendo-native-capabilities',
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
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Orchard World.SMC' }),
    );
    await expect(await canvas.findByText('Opening file check…')).toBeVisible();
    await expect(readNativeCapabilities).toHaveBeenCalled();
    await expect(read).not.toHaveBeenCalled();
    await expect(check).not.toHaveBeenCalled();
    await expect(canvas.queryByRole('button', { name: 'Check file' })).not.toBeInTheDocument();
    confirmCapabilities();
    const action = await canvas.findByRole('button', { name: 'Check file' });
    await waitFor(() => expect(read).toHaveBeenCalledWith('snes-smc', SUPER_NINTENDO_SYSTEM_ID));
    await waitFor(() => expect(action).not.toHaveAttribute('aria-disabled', 'true'));
    await userEvent.click(action);
    await expect(await canvas.findByText('Listed as compatible')).toBeVisible();
    await expect(check).toHaveBeenCalledWith('snes-smc', SUPER_NINTENDO_SYSTEM_ID);
    await expect(
      read.mock.calls.every(([, systemId]) => systemId === SUPER_NINTENDO_SYSTEM_ID),
    ).toBe(true);
  },
};

type SuperNintendoCopy = NonNullable<ApplicationClient['verifiedSuperNintendoCopy']>;
const output = '/example/Games/Verified Orchard World.sfc';
const save = fn<SuperNintendoCopy['save']>(async (copyId) => {
  const checked = identities.get(copyId);
  if (checked?.state !== 'listed_compatible' || !checked.observation) {
    throw new Error('The story needs a checked Super Nintendo cartridge.');
  }
  const { raHash, fileSha256, engineVersion, readerVersion, validatorVersion } =
    checked.observation;
  return {
    state: 'prepared',
    copy: {
      copyId,
      systemId: checked.systemId,
      sourceSha256: fileSha256,
      output,
      outputSha256: fileSha256,
      outputBytes: 33280,
      directorySyncError: null,
      raHash,
      engineVersion,
      readerVersion,
      validatorVersion,
      listing: checked.listing,
    },
  };
});
const open = fn<SuperNintendoCopy['open']>(async () => ({ state: 'output_changed' }));

export const SavesACopierHeaderedCartridgeAsASeparateSfcCopy: Story = {
  args: {
    client: {
      ...client,
      id: 'raw-super-nintendo-verified-copy',
      readCapabilities: async () => ({
        ...(await client.readCapabilities()),
        verifiedSuperNintendoCopy: true,
      }),
      verifiedSuperNintendoCopy: { save, open },
    },
  },
  beforeEach: () => {
    identities.clear();
    check.mockClear();
    read.mockClear();
    save.mockClear();
    open.mockClear();
    save.mockResolvedValueOnce(null);
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Orchard World.SMC' }),
    );
    const action = await canvas.findByRole('button', { name: 'Check file' });
    await waitFor(() => expect(action).not.toHaveAttribute('aria-disabled', 'true'));
    await userEvent.click(action);
    const saveCopy = await canvas.findByRole('button', {
      name: 'Save separate Super Nintendo copy',
    });
    await userEvent.click(saveCopy);
    await waitFor(() => expect(saveCopy).not.toHaveAttribute('aria-disabled', 'true'));
    await expect(
      canvas.queryByRole('button', { name: 'Open prepared copy' }),
    ).not.toBeInTheDocument();
    await userEvent.click(saveCopy);
    await expect(await canvas.findByText(output)).toBeVisible();
    await expect(save).toHaveBeenLastCalledWith(
      'snes-smc',
      '4'.repeat(64),
      910000003,
      'b'.repeat(64),
    );
    await expect(canvas.queryByRole('button', { name: /^Play/ })).not.toBeInTheDocument();
    await userEvent.click(canvas.getByRole('button', { name: 'Open prepared copy' }));
    await expect(open).toHaveBeenCalledWith(
      expect.objectContaining({ systemId: SUPER_NINTENDO_SYSTEM_ID, output }),
    );
  },
};
