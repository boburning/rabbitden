import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, waitFor, within } from 'storybook/test';

import { libraryPageRequest } from '../lib/library-search';
import { ApplicationScenario } from './ApplicationScenario';
import { createPagedLibraryScenario } from './library-scenarios';

const meta = {
  component: ApplicationScenario,
  args: { scenario: 'offline' },
  loaders: [async () => ({ fixture: createPagedLibraryScenario() })],
  render: (args, { loaded }) => (
    <ApplicationScenario
      {...args}
      client={pagedFixture(loaded.fixture)}
      initialEntry={typeof loaded.initialEntry === 'string' ? loaded.initialEntry : '/library'}
    />
  ),
} satisfies Meta<typeof ApplicationScenario>;
export default meta;
type Story = StoryObj<typeof meta>;
const inventoryTable = { name: 'Indexed files and their last observed availability' };

function pagedFixture(value: unknown) {
  if (
    !value ||
    typeof value !== 'object' ||
    !('id' in value) ||
    value.id !== 'scenario-paged-library' ||
    !('publishRevision' in value) ||
    typeof value.publishRevision !== 'function' ||
    !('publishBeforeNextPageRead' in value) ||
    typeof value.publishBeforeNextPageRead !== 'function' ||
    !('failNextPageRead' in value) ||
    typeof value.failNextPageRead !== 'function' ||
    !('failNextIssueRead' in value) ||
    typeof value.failNextIssueRead !== 'function'
  )
    throw new Error('The story requires its bounded inventory fixture.');
  return value as ReturnType<typeof createPagedLibraryScenario>;
}

export const BoundedPages: Story = {
  loaders: [
    async () => {
      const fixture = createPagedLibraryScenario();
      const page = await fixture.readLibraryPage(libraryPageRequest({}));
      if (!page.nextCursor) throw new Error('The fixture needs a second page.');
      const search = new URLSearchParams({ cursor: JSON.stringify(page.nextCursor) });
      return { fixture, initialEntry: `/library?${search.toString()}` };
    },
  ],
  play: async ({ canvas, userEvent, loaded }) => {
    const fixture = pagedFixture(loaded.fixture);
    await expect(await canvas.findByRole('table', inventoryTable)).toBeVisible();
    const first = canvas.getByRole('button', { name: 'First page' });
    first.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText('Synthetic file 001.bin')).toBeVisible();
    await expect(canvas.queryByText('Synthetic file 051.bin')).not.toBeInTheDocument();
    await expect(first).not.toBeInTheDocument();
    await expect(canvas.getByRole('main')).toHaveFocus();
    await expect(
      within(canvas.getByRole('table', inventoryTable)).getAllByRole('row'),
    ).toHaveLength(51);
    await expect(canvas.getByText(/123 files in 2 folders/)).toBeVisible();
    await userEvent.click(
      canvas.getByRole('button', { name: 'View details for Synthetic file 001.bin' }),
    );
    await expect(
      canvas.getByRole('complementary', { name: 'Selected file details' }),
    ).toBeVisible();
    const next = canvas.getByRole('button', { name: 'Next page' });
    next.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText('Synthetic file 051.bin')).toBeVisible();
    await expect(next).toHaveFocus();
    await expect(canvas.queryByText('Synthetic file 001.bin')).not.toBeInTheDocument();
    await expect(
      canvas.queryByRole('complementary', { name: 'Selected file details' }),
    ).not.toBeInTheDocument();
    await expect(
      within(canvas.getByRole('table', inventoryTable)).getAllByRole('row'),
    ).toHaveLength(51);
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText('Synthetic file 123.bin')).toBeVisible();
    await expect(canvas.getByText('23 files on page 3')).toBeVisible();
    await expect(next).toHaveFocus();
    await expect(next).toHaveAttribute('aria-disabled', 'true');
    await userEvent.click(canvas.getByRole('button', { name: 'Previous page' }));
    await expect(await canvas.findByText('Synthetic file 051.bin')).toBeVisible();
    await userEvent.selectOptions(
      canvas.getByRole('combobox', { name: 'File availability' }),
      'missing',
    );
    await expect(await canvas.findByText('41 files')).toBeVisible();
    await expect(
      within(canvas.getByRole('table', inventoryTable)).getAllByRole('row'),
    ).toHaveLength(42);
    await userEvent.click(canvas.getByRole('link', { name: /^Handheld/ }));
    await userEvent.selectOptions(
      canvas.getByRole('combobox', { name: 'File availability' }),
      'missing',
    );
    const search = canvas.getByRole('searchbox', { name: 'Search files' });
    await userEvent.type(search, 'file 121');
    await expect(await canvas.findByText('1 file')).toBeVisible();
    await expect(canvas.getByText('Synthetic file 121.bin')).toBeVisible();
    await expect(search).toHaveFocus();
    await expect(
      within(canvas.getByRole('table', inventoryTable)).getAllByRole('row'),
    ).toHaveLength(2);
    await expect(canvas.getByText(/48 files in this folder/)).toBeVisible();

    await userEvent.click(canvas.getByRole('link', { name: /^Library/ }));
    await expect(await canvas.findByText('50 files on page 1')).toBeVisible();
    await userEvent.click(canvas.getByRole('button', { name: 'Next page' }));
    await expect(await canvas.findByText('Synthetic file 051.bin')).toBeVisible();
    fixture.publishRevision();
    await userEvent.click(canvas.getByRole('button', { name: 'Refresh library' }));
    await expect(
      await canvas.findByText(/Returned to the first page of the current inventory/),
    ).toBeVisible();
    await expect(await canvas.findByText('Synthetic file 001.bin')).toBeVisible();
    await expect(canvas.queryByText('Synthetic file 051.bin')).not.toBeInTheDocument();
    await expect(canvas.getByText(/124 files in 2 folders/)).toBeVisible();
  },
};

export const PageReadRecovery: Story = {
  loaders: [
    async () => {
      const fixture = createPagedLibraryScenario();
      fixture.failNextPageRead();
      return { fixture };
    },
  ],
  play: async ({ canvas, userEvent, loaded }) => {
    const fixture = pagedFixture(loaded.fixture);
    await expect(await canvas.findByRole('alert')).toHaveTextContent('Couldn’t load these files');
    await expect(canvas.queryByRole('table', inventoryTable)).not.toBeInTheDocument();
    await expect(canvas.queryByText('No files match')).not.toBeInTheDocument();
    const retry = canvas.getByRole('button', { name: 'Retry page' });
    retry.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByRole('table', inventoryTable)).toBeVisible();
    await expect(canvas.getByRole('region', { name: 'Library results' })).toHaveFocus();
    await expect(canvas.queryByRole('alert')).not.toBeInTheDocument();
    fixture.failNextPageRead();
    await userEvent.click(canvas.getByRole('button', { name: 'Refresh library' }));
    await expect(await canvas.findByRole('alert')).toHaveTextContent(
      'Couldn’t refresh these files',
    );
    await expect(canvas.getByRole('table', inventoryTable)).toBeVisible();
    await expect(
      within(canvas.getByRole('table', inventoryTable)).getAllByRole('row'),
    ).toHaveLength(51);
    await userEvent.click(canvas.getByRole('button', { name: 'Retry page' }));
    await waitFor(() => expect(canvas.queryByRole('alert')).not.toBeInTheDocument());
  },
};

export const RevisionReconciliation: Story = {
  loaders: [
    async () => {
      const fixture = createPagedLibraryScenario();
      fixture.publishBeforeNextPageRead();
      return { fixture };
    },
  ],
  play: async ({ canvas, userEvent, loaded }) => {
    const fixture = pagedFixture(loaded.fixture);
    await expect(await canvas.findByRole('table', inventoryTable)).toBeVisible();
    await expect(canvas.getByText(/124 files in 2 folders/)).toBeVisible();
    await expect(
      within(canvas.getByRole('table', inventoryTable)).getAllByRole('row'),
    ).toHaveLength(51);
    fixture.publishBeforeNextPageRead();
    await userEvent.click(canvas.getByRole('button', { name: 'Refresh library' }));
    await expect(await canvas.findByRole('alert')).toHaveTextContent(
      'The library changed while this page was loading',
    );
    await expect(canvas.getByText(/124 files in 2 folders/)).toBeVisible();
    await expect(canvas.getByRole('table', inventoryTable)).toBeVisible();
    await userEvent.click(canvas.getByRole('button', { name: 'Retry page' }));
    await expect(await canvas.findByText(/125 files in 2 folders/)).toBeVisible();
    await expect(await canvas.findByRole('table', inventoryTable)).toBeVisible();
    await waitFor(() => expect(canvas.queryByRole('alert')).not.toBeInTheDocument());
    await userEvent.click(
      canvas.getByRole('button', { name: 'View details for Synthetic file 001.bin' }),
    );
    const copy = canvas.getByRole('button', { name: 'Copy file path' });
    copy.focus();
    await expect(copy).toHaveFocus();
    fixture.publishRevision(true);
    await expect(await canvas.findByText(/126 files in 2 folders/)).toBeVisible();
    await waitFor(() =>
      expect(
        canvas.queryByRole('complementary', { name: 'Selected file details' }),
      ).not.toBeInTheDocument(),
    );
    await expect(canvas.getByRole('main')).toHaveFocus();
  },
};

export const IdentityPublicationKeepsDetailsAndPaging: Story = {
  loaders: [async () => ({ fixture: createPagedLibraryScenario({ raChecks: true }) })],
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Synthetic file 002.bin' }),
    );
    await expect(await canvas.findByText('No saved file check')).toBeVisible();
    const firstCheck = canvas.getByRole('button', { name: 'Check file' });
    firstCheck.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText('No match in imported public listings')).toBeVisible();
    await expect(canvas.getByText('e'.repeat(32))).toBeVisible();
    await expect(firstCheck).toHaveFocus();
    await expect(await canvas.findByText('50 files on page 1')).toBeVisible();
    await expect(
      within(canvas.getByRole('table', inventoryTable)).getAllByRole('row'),
    ).toHaveLength(51);

    await userEvent.click(canvas.getByRole('button', { name: 'Next page' }));
    await expect(await canvas.findByText('Synthetic file 051.bin')).toBeVisible();
    await expect(
      canvas.queryByRole('complementary', { name: 'Selected file details' }),
    ).not.toBeInTheDocument();
    await userEvent.click(canvas.getByRole('button', { name: 'Next page' }));
    await expect(await canvas.findByText('Synthetic file 101.bin')).toBeVisible();
    await expect(canvas.getByText('23 files on page 3')).toBeVisible();

    await userEvent.click(canvas.getByRole('button', { name: 'Previous page' }));
    await userEvent.click(
      await canvas.findByRole('button', { name: 'View details for Synthetic file 051.bin' }),
    );
    await expect(await canvas.findByText('No saved file check')).toBeVisible();
    const laterCheck = canvas.getByRole('button', { name: 'Check file' });
    laterCheck.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText('No match in imported public listings')).toBeVisible();
    await expect(
      await canvas.findByRole('button', { name: 'View details for Synthetic file 001.bin' }),
    ).toBeVisible();
    await expect(canvas.getByText('50 files on page 1')).toBeVisible();
    await expect(canvas.getByRole('heading', { name: 'Synthetic file 051.bin' })).toBeVisible();
    await expect(canvas.getByText('e'.repeat(32))).toBeVisible();
    await expect(laterCheck).toHaveFocus();
    await expect(
      within(canvas.getByRole('table', inventoryTable)).getAllByRole('row'),
    ).toHaveLength(51);

    await userEvent.click(canvas.getByRole('button', { name: 'Next page' }));
    await expect(await canvas.findByText('Synthetic file 051.bin')).toBeVisible();
    await expect(
      canvas.queryByRole('complementary', { name: 'Selected file details' }),
    ).not.toBeInTheDocument();
    await userEvent.click(canvas.getByRole('button', { name: 'Next page' }));
    await expect(await canvas.findByText('Synthetic file 101.bin')).toBeVisible();
    await expect(canvas.getByText('23 files on page 3')).toBeVisible();
    await expect(canvas.queryByRole('alert')).not.toBeInTheDocument();
  },
};

export const DiagnosticPages: Story = {
  play: async ({ canvas, userEvent, loaded }) => {
    const fixture = pagedFixture(loaded.fixture);
    await expect(await canvas.findByText('Review 57 issues')).toBeVisible();
    await expect(fixture.issueReads).toBe(0);
    await userEvent.click(canvas.getByText('Review 57 issues'));
    await expect(await canvas.findByText('25 issues on this page · 57 total')).toBeVisible();
    await expect(fixture.issueReads).toBe(1);
    await expect(
      canvas.getByRole('region', { name: 'Scan issues on this page' }),
    ).toHaveTextContent('Synthetic diagnostic 001.');
    await userEvent.click(canvas.getByRole('button', { name: 'Next issue page' }));
    await expect(await canvas.findByText(/Synthetic diagnostic 026\./)).toBeVisible();
    await expect(canvas.queryByText(/Synthetic diagnostic 001\./)).not.toBeInTheDocument();
    fixture.failNextIssueRead();
    await userEvent.click(canvas.getByRole('button', { name: 'Next issue page' }));
    await expect(await canvas.findByRole('alert')).toHaveTextContent('Couldn’t load scan issues');
    await expect(canvas.queryByText(/Synthetic diagnostic 026\./)).not.toBeInTheDocument();
    const retry = canvas.getByRole('button', { name: 'Reload scan issues' });
    retry.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText('7 issues on this page · 57 total')).toBeVisible();
    await expect(retry).not.toBeInTheDocument();
    await expect(canvas.getByRole('group', { name: 'Scan issue details' })).toHaveFocus();
    await expect(canvas.getByRole('button', { name: 'Next issue page' })).toHaveAttribute(
      'aria-disabled',
      'true',
    );
    await userEvent.click(canvas.getByRole('button', { name: 'First issue page' }));
    await expect(await canvas.findByText(/Synthetic diagnostic 001\./)).toBeVisible();
    await userEvent.click(canvas.getByText('Review 57 issues'));
    await waitFor(() =>
      expect(
        canvas.queryByRole('region', { name: 'Scan issues on this page' }),
      ).not.toBeInTheDocument(),
    );
  },
};
