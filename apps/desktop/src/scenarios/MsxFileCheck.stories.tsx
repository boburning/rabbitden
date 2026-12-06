import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, fn, waitFor } from 'storybook/test';

import { createFixtureClient, type ApplicationClient } from '../lib/application-client';
import { MSX_SYSTEM_ID } from '../lib/library-queries';
import { sampleLibrary } from '../lib/samples';
import { ApplicationScenario } from './ApplicationScenario';
import { unavailableAchievementDates } from './library-scenarios';

const meta = {
  component: ApplicationScenario,
  args: { scenario: 'offline' },
} satisfies Meta<typeof ApplicationScenario>;
export default meta;

const library = sampleLibrary();
const original = library.entries[0];
if (!original) throw new Error('The MSX story needs scanned media.');
const media = (
  [
    ['First.MX1', 'MX1'],
    ['Second.MX2', 'MX2'],
    ['Tape.CAS', 'CAS'],
    ['Generic.ROM', 'ROM'],
    ['Generic.RI', 'RI'],
  ] as const
).map(([fileName, extension]) => ({
  ...original,
  id: fileName,
  fileName: fileName,
  extension,
  relativePath: fileName,
  path: '/example/Games/' + fileName,
}));
const fixture = createFixtureClient('msx-media-check', { ...library, entries: media }, true);
type IdentityClient = NonNullable<ApplicationClient['retroAchievements']>;
const read = fn<IdentityClient['read']>(async (copyId, systemId) => ({
  identity: { copyId, systemId, state: 'unobserved', observation: null },
  ownership: { state: 'hash_unavailable' },
}));
const check = fn<IdentityClient['check']>(async (copyId, systemId) => ({
  identity: null,
  probe: { copyId, systemId, result: { state: 'unsupported_format' } },
}));
const client = {
  ...fixture,
  environment: 'native',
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
} satisfies ApplicationClient;

export const CheckMsxCartridgeAndCassetteFiles: StoryObj<typeof meta> = {
  args: { client },
  beforeEach: () => {
    read.mockClear();
    check.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    for (const file of media) {
      await userEvent.click(
        await canvas.findByRole('button', { name: `View details for ${file.fileName}` }),
      );
      const isCassette = file.extension === 'CAS';
      if (file.extension === 'ROM' || file.extension === 'RI') {
        await expect(
          await canvas.findByText(
            'Check a NES/Famicom cartridge image in iNES or NES 2.0 format against saved RetroAchievements data.',
          ),
        ).toBeVisible();
      } else {
        await expect(
          await canvas.findByText(
            `Check this MSX ${isCassette ? 'cassette image' : 'cartridge'} against saved RetroAchievements data.`,
          ),
        ).toBeVisible();
        const action = await canvas.findByRole('button', { name: 'Check file' });
        await waitFor(() => expect(action).not.toHaveAttribute('aria-disabled', 'true'));
        action.focus();
        await userEvent.keyboard('{Enter}');
        await expect(
          await canvas.findByText(
            `File format not supported. Choose a ${isCassette ? 'cassette image' : 'cartridge file'} for MSX.`,
          ),
        ).toBeVisible();
        await expect(read).toHaveBeenLastCalledWith(file.id, MSX_SYSTEM_ID);
        await expect(check).toHaveBeenLastCalledWith(file.id, MSX_SYSTEM_ID);
        await expect(action).toHaveFocus();
      }
      await userEvent.click(canvas.getByRole('button', { name: 'Close file details' }));
    }
    await expect(check).toHaveBeenCalledTimes(3);
  },
};

const tape = media.find((file) => file.fileName === 'Tape.CAS');
if (!tape) throw new Error('The MSX save story needs a scanned cassette.');
const archive = {
  ...tape,
  id: 'Archive.CAS',
  fileName: 'Archive.CAS',
  relativePath: 'Archive.CAS',
  path: '/example/Games/Archive.CAS',
};
const listing = {
  pageGameId: 78110,
  sourceUrl: 'https://retroachievements.org/game/78110/hashes',
  title: 'Synthetic MSX cassette',
  capturedAt: '2026-01-01T00:00:00Z',
  captureSha256: 'a'.repeat(64),
  labels: [],
};
const observation = {
  raHash: '8b1841adc8ec4935c28a80e773884cf5',
  fileSha256: tape.sha256,
  engineVersion: 'fixture',
  readerVersion: 'fixture',
  validatorVersion: 'fixture',
  observedAt: listing.capturedAt,
};
type CassetteService = NonNullable<ApplicationClient['verifiedMsxCassetteCopy']>;
const saveCopy = fn<CassetteService['save']>(async (copyId, sourceSha256) => ({
  state: 'prepared',
  copy: {
    ...observation,
    copyId,
    systemId: MSX_SYSTEM_ID,
    sourceSha256,
    output: '/example/Games/Prepared.cas',
    outputBytes: 41,
    outputSha256: sourceSha256,
    listing,
    directorySyncError: null,
  },
}));
const openCopy = fn<CassetteService['open']>(async () => ({ state: 'output_changed' }));
const copyClient: ApplicationClient = {
  ...createFixtureClient('msx-cassette-copy', { ...library, entries: [...media, archive] }, true),
  environment: 'native',
  readCapabilities: async () => ({
    ...(await client.readCapabilities()),
    verifiedDedicatedCartridgeCopy: true,
  }),
  retroAchievements: {
    ...client.retroAchievements,
    read: async (copyId, systemId) => ({
      identity: {
        copyId,
        systemId,
        state: 'listed_compatible',
        observation: { ...observation, rawInput: copyId !== archive.id },
        listing,
      },
      ownership: { state: 'unknown' },
    }),
  },
  verifiedMsxCassetteCopy: { save: saveCopy, open: openCopy },
};

export const SavesOnlyAVerifiedRawMsxCassette: StoryObj<typeof meta> = {
  args: { client: copyClient },
  beforeEach: () => {
    saveCopy.mockClear();
    openCopy.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(await canvas.findByRole('button', { name: 'View details for Tape.CAS' }));
    const save = await canvas.findByRole('button', { name: 'Save separate cassette image' });
    save.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText('Saved a verified cassette image.')).toBeVisible();
    await expect(saveCopy).toHaveBeenCalledWith(
      tape.id,
      tape.sha256,
      listing.pageGameId,
      listing.captureSha256,
    );
    await userEvent.click(canvas.getByRole('button', { name: 'Open prepared copy' }));
    await expect(openCopy).toHaveBeenLastCalledWith(
      expect.objectContaining({
        copyId: tape.id,
        systemId: MSX_SYSTEM_ID,
        output: '/example/Games/Prepared.cas',
        outputSha256: tape.sha256,
      }),
    );
    await expect(
      await canvas.findByText(
        'The prepared file has changed. Check its location or prepare a new copy.',
      ),
    ).toBeVisible();
    await userEvent.click(canvas.getByRole('button', { name: 'Close file details' }));
    for (const fileName of [archive.fileName, 'First.MX1']) {
      await userEvent.click(
        await canvas.findByRole('button', { name: `View details for ${fileName}` }),
      );
      await expect(await canvas.findByText('Listed as compatible')).toBeVisible();
      await expect(
        canvas.queryByRole('button', { name: 'Save separate cassette image' }),
      ).toBeNull();
      await userEvent.click(canvas.getByRole('button', { name: 'Close file details' }));
    }
    await expect(saveCopy).toHaveBeenCalledTimes(1);
  },
};
