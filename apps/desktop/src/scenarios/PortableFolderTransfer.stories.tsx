import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, fn } from 'storybook/test';

import { createFixtureClient, type ApplicationClient } from '../lib/application-client';
import { emptyLibrary } from '../lib/library-state';
import { ApplicationScenario } from './ApplicationScenario';

type PortableClient = NonNullable<ApplicationClient['portable']>;
const archive = '/fixtures/portable.sqlite3';
const directory = '/fixtures/local-games';
const root = '0123456789abcdef0123456789abcdef';
const fingerprint = 'a'.repeat(64);
const catalog = {
  formatVersion: 1,
  fingerprint,
  rootCount: 1,
  copyCount: 1,
  roots: [{ id: root, copyCount: 1 }],
  nextAfter: null,
};

const bind = fn<PortableClient['bind']>(async () => ({
  rootId: root,
  folder: directory,
  copyCount: 1,
}));

function client(overrides: Partial<PortableClient> = {}): ApplicationClient {
  return {
    ...createFixtureClient('portable-transfer', emptyLibrary),
    environment: 'fixture',
    portable: {
      selectOutput: async () => archive,
      selectArchive: async () => archive,
      selectFolder: async () => directory,
      export: async () => catalog,
      readFolders: async () => catalog,
      readCopies: async () => ({
        rootId: root,
        copies: [{ id: '192837465abcdef0192837465abcdef0', relativePath: 'nested/sample.bin' }],
        nextAfter: null,
      }),
      bind,
      ...overrides,
    },
  };
}

const meta = {
  component: ApplicationScenario,
  args: { scenario: 'offline', initialEntry: '/recovery' },
} satisfies Meta<typeof ApplicationScenario>;
export default meta;
type Story = StoryObj<typeof meta>;

export const ExportAndBind: Story = {
  args: { client: client() },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(await canvas.findByText('Transfer folder records'));
    await userEvent.click(canvas.getByRole('button', { name: 'Export folder records' }));
    await expect(await canvas.findByText(/Exported records for 1 folder to/)).toBeVisible();
    await userEvent.click(canvas.getByRole('button', { name: 'Choose library export' }));
    const folder = await canvas.findByRole('combobox', { name: 'Folder from export' });
    await userEvent.selectOptions(folder, root);
    await userEvent.click(await canvas.findByText('Review saved paths'));
    await expect(canvas.getByText('nested/sample.bin')).toBeVisible();
    await expect(canvas.getByRole('button', { name: 'Bind folder' })).toBeDisabled();
    await userEvent.click(canvas.getByRole('button', { name: 'Choose local folder' }));
    const apply = canvas.getByRole('button', { name: 'Bind folder' });
    apply.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText(/Scan the folder in Library/)).toBeVisible();
    await expect(bind).toHaveBeenCalledWith(archive, root, directory, fingerprint);
    await expect(apply).toHaveFocus();
    await expect(apply).toHaveAttribute('aria-disabled', 'true');
    await expect(canvas.getByRole('link', { name: 'Open bound folder' })).toHaveAttribute(
      'href',
      `/library?folder=${root}`,
    );
  },
};

const firstPage = Array.from({ length: 64 }, (_, index) => ({
  id: index.toString(16).padStart(32, '0'),
  copyCount: 1,
}));
const nextAfter = firstPage[63]?.id ?? '';
const readFolderPages = fn<PortableClient['readFolders']>(async (_path, after) =>
  after
    ? { ...catalog, rootCount: 65, copyCount: 65 }
    : {
        ...catalog,
        rootCount: 65,
        copyCount: 65,
        roots: firstPage,
        nextAfter,
      },
);

export const PortableFolderPaging: Story = {
  args: { client: client({ readFolders: readFolderPages }) },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(await canvas.findByText('Transfer folder records'));
    await userEvent.click(canvas.getByRole('button', { name: 'Choose library export' }));
    const next = await canvas.findByRole('button', { name: 'Next folders' });
    next.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByRole('option', { name: new RegExp(root) })).toBeInTheDocument();
    await expect(readFolderPages).toHaveBeenCalledWith(archive, nextAfter, fingerprint);
    await expect(next).toHaveFocus();
    await expect(next).toHaveAttribute('aria-disabled', 'true');
  },
};

export const RecoverFromPagingFailure: Story = {
  args: {
    client: client({
      readFolders: async (_path, after) => {
        if (after) throw new Error('The next page could not be read.');
        return { ...catalog, rootCount: 65, copyCount: 65, roots: firstPage, nextAfter };
      },
    }),
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(await canvas.findByText('Transfer folder records'));
    await userEvent.click(canvas.getByRole('button', { name: 'Choose library export' }));
    const next = await canvas.findByRole('button', { name: 'Next folders' });
    next.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText('The next page could not be read.')).toBeVisible();
    await expect(next).toHaveFocus();
    const first = canvas.getByRole('button', { name: 'First folders' });
    first.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByLabelText('Folder from export')).toBeVisible();
    await expect(first).toHaveFocus();
  },
};
