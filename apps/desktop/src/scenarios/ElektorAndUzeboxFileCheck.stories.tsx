import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, fn, waitFor } from 'storybook/test';

import { createFixtureClient, type ApplicationClient } from '../lib/application-client';
import { ELEKTOR_SYSTEM_ID, UZEBOX_SYSTEM_ID } from '../lib/library-queries';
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
if (!original) throw new Error('The story needs scanned Elektor and Uzebox files.');
const media = (
  [
    ['Program.TVC', 'tvc', ELEKTOR_SYSTEM_ID, 'Elektor TV Games Computer program'],
    ['Game.UZE', 'uze', UZEBOX_SYSTEM_ID, 'Uzebox package'],
  ] as const
).map(([fileName, extension, systemId, label]) => ({
  ...original,
  id: fileName,
  fileName,
  extension,
  relativePath: fileName,
  path: '/example/Games/' + fileName,
  systemId,
  label,
}));
const fixture = createFixtureClient(
  'elektor-and-uzebox-check',
  { ...library, entries: media },
  true,
);
type IdentityClient = NonNullable<ApplicationClient['retroAchievements']>;
const read = fn<IdentityClient['read']>(async (copyId, systemId) => ({
  identity: { copyId, systemId, state: 'unobserved', observation: null },
  ownership: { state: 'hash_unavailable' },
}));
const check = fn<IdentityClient['check']>(async (copyId, systemId) => ({
  identity: null,
  probe: { copyId, systemId, result: { state: 'rejected_image' } },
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

export const ChecksTheSelectedElektorOrUzeboxFile: StoryObj<typeof meta> = {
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
      await expect(
        await canvas.findByText(`Check this ${file.label} against saved RetroAchievements data.`),
      ).toBeVisible();
      const action = await canvas.findByRole('button', { name: 'Check file' });
      await waitFor(() => expect(action).not.toHaveAttribute('aria-disabled', 'true'));
      action.focus();
      await userEvent.keyboard('{Enter}');
      await expect(
        await canvas.findByText(`Couldn’t read a complete ${file.label} from this file.`),
      ).toBeVisible();
      await expect(read).toHaveBeenLastCalledWith(file.id, file.systemId);
      await expect(check).toHaveBeenLastCalledWith(file.id, file.systemId);
      await expect(action).toHaveFocus();
      await userEvent.click(canvas.getByRole('button', { name: 'Close file details' }));
    }
  },
};

const wrapperName = 'Archive.UZE';
const wrapped = {
  ...original,
  id: wrapperName,
  fileName: wrapperName,
  extension: 'uze',
  relativePath: wrapperName,
  path: `/example/Games/${wrapperName}`,
  systemId: UZEBOX_SYSTEM_ID,
};
const copyFixture = createFixtureClient(
  'save-elektor-and-uzebox',
  { ...library, entries: [...media, wrapped] },
  true,
);
const listing = {
  pageGameId: 78114,
  sourceUrl: 'https://retroachievements.org/game/78114/hashes',
  title: 'Synthetic console program',
  capturedAt: '2026-01-01T00:00:00Z',
  captureSha256: 'b'.repeat(64),
  labels: [],
};
type CopyService = NonNullable<ApplicationClient['verifiedUzeboxCopy']>;
const saveTvc = fn<CopyService['save']>(async () => ({
  state: 'listing_unverified',
  raHash: '0f8bf427aed78838d8b8dd82c64e2e31',
}));
const saveUze = fn<CopyService['save']>(async () => null);
const open = async () => ({ state: 'output_changed' }) as const;

const copyClient = {
  ...copyFixture,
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
        observation: {
          raHash:
            systemId === ELEKTOR_SYSTEM_ID
              ? '0f8bf427aed78838d8b8dd82c64e2e31'
              : '1d19ac8286563abf7688f6afb76f3a52',
          fileSha256: original.sha256,
          engineVersion: 'fixture',
          readerVersion: 'fixture',
          validatorVersion: 'fixture',
          observedAt: listing.capturedAt,
          rawInput: copyId !== wrapperName,
        },
        listing,
      },
      ownership: { state: 'unknown' },
    }),
  },
  verifiedElektorTvcCopy: { save: saveTvc, open },
  verifiedUzeboxCopy: { save: saveUze, open },
} satisfies ApplicationClient;

export const SavesOnlyTheCheckedRawElektorAndUzeboxFiles: StoryObj<typeof meta> = {
  args: { client: copyClient },
  beforeEach: () => {
    saveTvc.mockClear();
    saveUze.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    for (const [file, label, save] of [
      ['Program.TVC', 'Save separate Elektor TVC program', saveTvc],
      ['Game.UZE', 'Save separate Uzebox package', saveUze],
    ] as const) {
      await userEvent.click(
        await canvas.findByRole('button', { name: `View details for ${file}` }),
      );
      const action = await canvas.findByRole('button', { name: label });
      action.focus();
      await userEvent.keyboard('{Enter}');
      await expect(save).toHaveBeenCalledWith(
        file,
        original.sha256,
        listing.pageGameId,
        listing.captureSha256,
      );
      await userEvent.click(canvas.getByRole('button', { name: 'Close file details' }));
    }
    await userEvent.click(
      await canvas.findByRole('button', { name: `View details for ${wrapperName}` }),
    );
    await expect(await canvas.findByText('Listed as compatible')).toBeVisible();
    await expect(canvas.queryByRole('button', { name: 'Save separate Uzebox package' })).toBeNull();
    await expect(saveUze).toHaveBeenCalledTimes(1);
  },
};
