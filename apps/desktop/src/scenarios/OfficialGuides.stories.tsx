import type { Meta, StoryObj } from '@storybook/react-vite';
import { createMemoryHistory } from '@tanstack/react-router';
import { expect, fn, waitFor, within } from 'storybook/test';

import { ApplicationScenario } from './ApplicationScenario';

const meta = {
  component: ApplicationScenario,
  args: { scenario: 'offline' },
} satisfies Meta<typeof ApplicationScenario>;
export default meta;
type Story = StoryObj<typeof meta>;

const supportAddress =
  'https://docs.retroachievements.org/general/emulator-support-and-issues.html';

export const FindsTheOfficialSourceAndRestoresSearchOnBack: Story = {
  loaders: [async () => ({ history: createMemoryHistory({ initialEntries: ['/guides'] }) })],
  render: (args, { loaded }) => (
    <ApplicationScenario
      {...args}
      history={loaded.history as ReturnType<typeof createMemoryHistory>}
    />
  ),
  play: async ({ canvas, canvasElement, userEvent, loaded }) => {
    const history = loaded.history as ReturnType<typeof createMemoryHistory>;
    const input = await canvas.findByRole('searchbox', { name: 'Find a guide' });
    await userEvent.type(input, 'emulator');
    const result = canvas.getByRole('link', { name: 'RetroAchievements emulator support' });
    result.focus();
    await userEvent.keyboard('{Enter}');
    const heading = await canvas.findByRole('heading', {
      name: 'RetroAchievements emulator support',
    });
    await waitFor(() => expect(heading).toHaveFocus());
    await expect(history.location.search).toContain('guide=emulator-support');
    await expect(history.location.search).toContain('q=emulator');
    await expect(canvas.getByText('Published by RetroAchievements')).toBeVisible();
    await expect(canvas.getByText(supportAddress)).toBeVisible();
    const navigator = heading.ownerDocument.defaultView?.navigator ?? globalThis.navigator;
    const previous = Object.getOwnPropertyDescriptor(navigator, 'clipboard');
    const writeText = fn<(value: string) => Promise<void>>(async () => undefined);
    Object.defineProperty(navigator, 'clipboard', { configurable: true, value: { writeText } });
    try {
      await userEvent.click(canvas.getByRole('button', { name: 'Copy guide address' }));
      await expect(writeText).toHaveBeenLastCalledWith(supportAddress);
      await expect(
        await canvas.findByRole('button', { name: 'guide address copied' }),
      ).toBeVisible();
      writeText.mockRejectedValueOnce(new Error('Clipboard permission refused'));
      await userEvent.click(canvas.getByRole('button', { name: 'guide address copied' }));
      await expect(
        await canvas.findByText('Couldn’t copy the text. Select it and copy it manually.'),
      ).toBeVisible();
      await expect(canvas.getByText(supportAddress)).toBeVisible();
    } finally {
      if (previous) Object.defineProperty(navigator, 'clipboard', previous);
      else Reflect.deleteProperty(navigator, 'clipboard');
    }

    history.back();
    await expect(await canvas.findByRole('searchbox', { name: 'Find a guide' })).toHaveValue(
      'emulator',
    );
    await waitFor(() =>
      expect(
        canvas.getByRole('link', { name: 'RetroAchievements emulator support' }),
      ).toHaveFocus(),
    );
    await userEvent.click(canvas.getByRole('link', { name: /^Emulators$/ }));
    await userEvent.click(await canvas.findByRole('link', { name: 'Official emulator support' }));
    await expect(await canvas.findByText(supportAddress)).toBeVisible();
    await expect(
      canvas.getByRole('heading', { level: 1, name: 'RetroAchievements emulator support' }),
    ).toHaveFocus();
    await userEvent.click(canvas.getByRole('button', { name: 'Search workspace' }));
    const shell = within(canvasElement.ownerDocument.body);
    const palette = within(await shell.findByRole('dialog', { name: 'Search workspace' }));
    await userEvent.click(palette.getByRole('button', { name: /^Guides$/ }));
    await expect(await canvas.findByRole('searchbox', { name: 'Find a guide' })).toBeVisible();
    await expect(history.location.search).not.toContain('guide=');
  },
};

export const RecoversAnUnavailableGuideAndClearsTheSearch: Story = {
  render: (args) => (
    <ApplicationScenario
      {...args}
      history={createMemoryHistory({
        initialEntries: ['/guides?guide=start%3Aretroachievements-faq'],
      })}
    />
  ),
  play: async ({ canvas, userEvent }) => {
    await expect(await canvas.findByRole('heading', { name: 'Guide unavailable' })).toBeVisible();
    await userEvent.click(canvas.getByRole('link', { name: 'Return to guide search' }));
    const input = await canvas.findByRole('searchbox', { name: 'Find a guide' });
    await expect(input).toHaveFocus();
    await userEvent.type(input, 'retired-source');
    await expect(canvas.getByText('No guides match your search.')).toBeVisible();
    await userEvent.click(canvas.getByRole('button', { name: 'Clear' }));
    await expect(input).toHaveFocus();
    await expect(input).toHaveValue('');
    await expect(
      canvas.getByRole('link', { name: 'RetroArch and Libretro documentation' }),
    ).toBeVisible();
  },
};

export const OpensAStartingGuideAndRestoresItsLinkOnReturn: Story = {
  loaders: [async () => ({ history: createMemoryHistory({ initialEntries: ['/guides'] }) })],
  render: (args, { loaded }) => (
    <ApplicationScenario
      {...args}
      history={loaded.history as ReturnType<typeof createMemoryHistory>}
    />
  ),
  play: async ({ canvas, userEvent, loaded }) => {
    const history = loaded.history as ReturnType<typeof createMemoryHistory>;
    const start = await canvas.findByRole('region', { name: 'Start here' });
    const paths = within(start);
    await expect(paths.getAllByRole('link')).toHaveLength(4);
    const support = paths.getByRole('link', { name: 'Get support' });
    support.focus();
    await userEvent.keyboard('{Enter}');
    const heading = await canvas.findByRole('heading', { name: 'RetroAchievements FAQ' });
    await expect(heading).toHaveFocus();
    await expect(history.location.search).toContain('guide=retroachievements-faq');

    history.back();
    const returned = await canvas.findByRole('link', { name: 'Get support' });
    await expect(returned).toHaveFocus();
    await userEvent.keyboard('{Enter}');
    await userEvent.click(await canvas.findByRole('link', { name: 'Return to guide search' }));
    await expect(await canvas.findByRole('link', { name: 'Get support' })).toHaveFocus();
  },
};

export const ShowsTheExactReviewedDraftAndAnUnpinnedPublisherIndex: Story = {
  render: (args) => (
    <ApplicationScenario
      {...args}
      history={createMemoryHistory({
        initialEntries: ['/guides?guide=retroachievements-setup&q=setup'],
      })}
    />
  ),
  play: async ({ canvas, userEvent }) => {
    const draft = await canvas.findByRole('heading', { name: 'RetroAchievements setup guide' });
    await expect(draft).toHaveFocus();
    const revisionAddress =
      'https://github.com/RetroAchievements/docs/blob/6baeb57192906fcb18e84c7fae398dbfca0ff86d/docs/general/setup-guide.md';
    await userEvent.click(canvas.getByText('Review & source notes'));
    await expect(canvas.getByText('Draft at the time of review.', { exact: false })).toBeVisible();
    await expect(canvas.getByText(revisionAddress)).toBeVisible();
    await expect(canvas.getByText('December 1, 2026')).toHaveAttribute('datetime', '2026-12-01');
    const navigator = draft.ownerDocument.defaultView?.navigator ?? globalThis.navigator;
    const previous = Object.getOwnPropertyDescriptor(navigator, 'clipboard');
    const writeText = fn<(value: string) => Promise<void>>(async () => undefined);
    Object.defineProperty(navigator, 'clipboard', { configurable: true, value: { writeText } });
    try {
      await userEvent.click(canvas.getByRole('button', { name: 'Copy reviewed revision address' }));
      await expect(writeText).toHaveBeenLastCalledWith(revisionAddress);
    } finally {
      if (previous) Object.defineProperty(navigator, 'clipboard', previous);
      else Reflect.deleteProperty(navigator, 'clipboard');
    }
    await userEvent.click(canvas.getByRole('link', { name: 'Return to guide search' }));
    await expect(await canvas.findByRole('searchbox', { name: 'Find a guide' })).toHaveValue(
      'setup',
    );
    await userEvent.click(canvas.getByRole('link', { name: 'RetroAchievements documentation' }));
    await userEvent.click(await canvas.findByText('Review & source notes'));
    await expect(
      canvas.getByText('This publisher index has no recorded source revision.'),
    ).toBeVisible();
    await expect(
      canvas.queryByRole('button', { name: 'Copy reviewed revision address' }),
    ).toBeNull();
  },
};
