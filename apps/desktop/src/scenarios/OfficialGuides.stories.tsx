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
    await userEvent.click(canvas.getByRole('button', { name: 'Clear filters' }));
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

export const KeepsTopicAndTextOnGuideReturn: Story = {
  loaders: [
    async () => ({
      history: createMemoryHistory({ initialEntries: ['/guides?topic=support&q=emulator'] }),
    }),
  ],
  render: (args, { loaded }) => (
    <ApplicationScenario
      {...args}
      history={loaded.history as ReturnType<typeof createMemoryHistory>}
    />
  ),
  play: async ({ canvas, userEvent, loaded }) => {
    const history = loaded.history as ReturnType<typeof createMemoryHistory>;
    const topic = await canvas.findByRole('combobox', { name: 'Topic' });
    await expect(topic).toHaveValue('support');
    await expect(canvas.getByRole('searchbox', { name: 'Find a guide' })).toHaveValue('emulator');
    await expect(
      canvas.queryByRole('link', { name: 'Ways to contribute to RetroAchievements' }),
    ).toBeNull();
    const open = () => canvas.getByRole('link', { name: 'RetroAchievements emulator support' });
    open().focus();
    await userEvent.keyboard('{Enter}');
    const heading = await canvas.findByRole('heading', {
      name: 'RetroAchievements emulator support',
    });
    await expect(heading).toHaveFocus();
    await expect(history.location.search).toContain('topic=support');
    await expect(history.location.search).toContain('q=emulator');
    history.back();
    const restoredTopic = await canvas.findByRole('combobox', { name: 'Topic' });
    await expect(restoredTopic).toHaveValue('support');
    await expect(open()).toHaveFocus();
    await userEvent.keyboard('{Enter}');
    await userEvent.click(await canvas.findByRole('link', { name: 'Return to guide search' }));
    await expect(await canvas.findByRole('combobox', { name: 'Topic' })).toHaveValue('support');
    await expect(open()).toHaveFocus();
    await userEvent.selectOptions(canvas.getByRole('combobox', { name: 'Topic' }), 'creating');
    await expect(canvas.getByRole('searchbox', { name: 'Find a guide' })).toHaveValue('emulator');
    await expect(await canvas.findByText('No guides match your search.')).toBeVisible();
    await userEvent.click(canvas.getByRole('button', { name: 'Clear filters' }));
    await expect(canvas.getByRole('searchbox', { name: 'Find a guide' })).toHaveFocus();
    await expect(canvas.getByRole('searchbox', { name: 'Find a guide' })).toHaveValue('');
    await expect(canvas.getByRole('combobox', { name: 'Topic' })).toHaveValue('');
    await expect(await canvas.findByRole('heading', { name: 'Start here' })).toBeVisible();
    await expect(history.location.search).toBe('');
    await userEvent.selectOptions(canvas.getByRole('combobox', { name: 'Topic' }), 'contributing');
    await expect(
      canvas.getByRole('link', { name: 'Ways to contribute to RetroAchievements' }),
    ).toBeVisible();
    await expect(canvas.queryByRole('link', { name: 'RetroAchievements FAQ' })).toBeNull();
  },
};

export const IgnoresAnUnrecognizedTopicInAReaderAddress: Story = {
  loaders: [
    async () => ({
      history: createMemoryHistory({
        initialEntries: ['/guides?topic=%5B%22support%22%5D&q=emulator&guide=emulator-support'],
      }),
    }),
  ],
  render: (args, { loaded }) => (
    <ApplicationScenario
      {...args}
      history={loaded.history as ReturnType<typeof createMemoryHistory>}
    />
  ),
  play: async ({ canvas, userEvent, loaded }) => {
    const history = loaded.history as ReturnType<typeof createMemoryHistory>;
    await expect(
      await canvas.findByRole('heading', { name: 'RetroAchievements emulator support' }),
    ).toHaveFocus();
    await userEvent.click(canvas.getByRole('link', { name: 'Return to guide search' }));
    await expect(await canvas.findByRole('combobox', { name: 'Topic' })).toHaveValue('');
    await expect(canvas.getByRole('searchbox', { name: 'Find a guide' })).toHaveValue('emulator');
    await expect(
      canvas.getByRole('link', { name: 'RetroAchievements emulator support' }),
    ).toHaveFocus();
    await expect(history.location.search).not.toContain('topic=');

    history.push('/guides?topic=support&q=%5B%22emulator%22%5D&guide=emulator-support');
    await expect(
      await canvas.findByRole('heading', { name: 'RetroAchievements emulator support' }),
    ).toBeVisible();
    await userEvent.click(canvas.getByRole('link', { name: 'Return to guide search' }));
    await expect(await canvas.findByRole('searchbox', { name: 'Find a guide' })).toHaveValue('');
    await expect(canvas.getByRole('combobox', { name: 'Topic' })).toHaveValue('support');
    await userEvent.click(canvas.getByRole('link', { name: 'RetroAchievements emulator support' }));
    await expect(
      await canvas.findByRole('heading', { name: 'RetroAchievements emulator support' }),
    ).toBeVisible();
    await expect(history.location.search).not.toContain('q=');
  },
};

export const FollowsReviewedCreatorGuidanceAndKeepsFilters: Story = {
  loaders: [
    async () => ({
      history: createMemoryHistory({
        initialEntries: ['/guides?guide=achievement-development&topic=creating&q=signal'],
      }),
    }),
  ],
  render: (args, { loaded }) => (
    <ApplicationScenario
      {...args}
      history={loaded.history as ReturnType<typeof createMemoryHistory>}
    />
  ),
  play: async ({ canvas, userEvent, loaded }) => {
    const history = loaded.history as ReturnType<typeof createMemoryHistory>;
    const related = within(
      await canvas.findByRole('region', { name: 'Continue with official guidance' }),
    );
    await userEvent.click(related.getByRole('link', { name: 'Junior Developer Program' }));
    const junior = await canvas.findByRole('heading', { name: 'Junior Developer Program' });
    await expect(junior).toHaveFocus();
    await expect(history.location.search).toContain('q=signal');
    await expect(history.location.search).toContain('topic=creating');
    const checkedRevision =
      'https://github.com/RetroAchievements/docs/blob/6baeb57192906fcb18e84c7fae398dbfca0ff86d/docs';
    await userEvent.click(canvas.getByText('Review & source notes'));
    await expect(
      canvas.getByText(`${checkedRevision}/developer-docs/jr-dev-rules.md`),
    ).toBeVisible();

    history.back();
    const start = await canvas.findByRole('heading', {
      name: 'Getting started as an achievement developer',
    });
    await expect(start).toHaveFocus();
    await userEvent.click(canvas.getByRole('link', { name: 'Development Claims' }));
    await expect(await canvas.findByRole('heading', { name: 'Development Claims' })).toHaveFocus();
    await userEvent.click(canvas.getByText('Review & source notes'));
    await expect(
      canvas.getByText(`${checkedRevision}/guidelines/developers/claims-system.md`),
    ).toBeVisible();
    await userEvent.click(canvas.getByRole('link', { name: 'Return to guide search' }));
    const search = await canvas.findByRole('searchbox', { name: 'Find a guide' });
    await expect(search).toHaveValue('signal');
    await expect(search).toHaveFocus();
    await expect(canvas.getByRole('combobox', { name: 'Topic' })).toHaveValue('creating');
    await userEvent.clear(search);
    await userEvent.type(search, 'junior');
    await expect(canvas.getByRole('link', { name: 'Junior Developer Program' })).toBeVisible();
  },
};

export const KeepsPlayerTestingAndDeveloperHashPoliciesDistinct: Story = {
  loaders: [
    async () => ({
      history: createMemoryHistory({
        initialEntries: ['/guides?guide=ways-to-contribute&topic=contributing&q=ways'],
      }),
    }),
  ],
  render: (args, { loaded }) => (
    <ApplicationScenario
      {...args}
      history={loaded.history as ReturnType<typeof createMemoryHistory>}
    />
  ),
  play: async ({ canvas, userEvent, loaded }) => {
    const history = loaded.history as ReturnType<typeof createMemoryHistory>;
    const player = await canvas.findByRole('link', { name: 'Player Compatibility Testing' });
    player.focus();
    await userEvent.keyboard('{Enter}');
    await expect(
      await canvas.findByRole('heading', { name: 'Player Compatibility Testing' }),
    ).toHaveFocus();
    await expect(history.location.search).toContain('topic=contributing');
    await expect(history.location.search).toContain('q=ways');
    await expect(
      canvas.getByText(
        'https://docs.retroachievements.org/guidelines/content/player-compatibility-testing.html',
      ),
    ).toBeVisible();
    await userEvent.click(canvas.getByText('Review & source notes'));
    await expect(
      canvas.getByText(
        'https://github.com/RetroAchievements/docs/blob/3d378ad85ffd1fc24bac7693a727dc962333eeff/docs/guidelines/content/player-compatibility-testing.md',
      ),
    ).toBeVisible();
    await expect(canvas.getByText('December 7, 2026')).toHaveAttribute('datetime', '2026-12-07');
    await userEvent.click(canvas.getByRole('link', { name: 'Return to guide search' }));
    const search = await canvas.findByRole('searchbox', { name: 'Find a guide' });
    await expect(search).toHaveValue('ways');
    await expect(search).toHaveFocus();
    await expect(canvas.getByRole('combobox', { name: 'Topic' })).toHaveValue('contributing');

    history.push('/guides?guide=achievement-development&topic=creating');
    const adding = await canvas.findByRole('link', { name: 'Adding Hashes' });
    adding.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByRole('heading', { name: 'Adding Hashes' })).toHaveFocus();
    await expect(
      canvas.getByText('https://docs.retroachievements.org/guidelines/content/adding-hashes.html'),
    ).toBeVisible();
    await userEvent.click(canvas.getByText('Review & source notes'));
    await expect(
      canvas.getByText(
        'https://github.com/RetroAchievements/docs/blob/8855db8601d692b8ed0a440461c8220f7d3f5f2f/docs/guidelines/content/adding-hashes.md',
      ),
    ).toBeVisible();
    await expect(canvas.getByRole('link', { name: 'Player Compatibility Testing' })).toBeVisible();
  },
};
