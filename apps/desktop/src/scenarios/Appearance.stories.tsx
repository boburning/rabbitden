import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, fireEvent, spyOn, waitFor, within } from 'storybook/test';

import { ApplicationScenario } from './ApplicationScenario';

const meta = {
  component: ApplicationScenario,
  args: { scenario: 'offline' },
} satisfies Meta<typeof ApplicationScenario>;
export default meta;
type Story = StoryObj<typeof meta>;

const storageKey = 'rabbitden.color-scheme';

export const ChooseASavedColorScheme: Story = {
  beforeEach: () => {
    const saved = localStorage.getItem(storageKey);
    localStorage.removeItem(storageKey);
    const existing = document.querySelector<HTMLMetaElement>('meta[name="color-scheme"]');
    const scheme = existing ?? document.createElement('meta');
    const content = scheme.content;
    scheme.name = 'color-scheme';
    scheme.content = 'light dark';
    if (!existing) document.head.append(scheme);
    return () => {
      if (saved === null) localStorage.removeItem(storageKey);
      else localStorage.setItem(storageKey, saved);
      if (existing) scheme.content = content;
      else scheme.remove();
    };
  },
  play: async ({ canvas, userEvent }) => {
    const navigation = within(
      await canvas.findByRole('complementary', { name: 'Application navigation' }),
    );
    const disclosure = await navigation.findByText('Appearance');
    disclosure.focus();
    await userEvent.keyboard('{Enter}');
    const select = navigation.getByRole('combobox', { name: 'Color scheme' });
    await expect(select).toHaveValue('system');
    await userEvent.selectOptions(select, 'dark');
    await expect(select).toHaveValue('dark');
    await expect(localStorage.getItem(storageKey)).toBe('dark');
    await expect(getComputedStyle(document.documentElement).colorScheme).toBe('dark');
    const original = localStorage.setItem.bind(localStorage);
    const write = spyOn(Storage.prototype, 'setItem').mockImplementation((key, value) => {
      if (key === storageKey) throw new DOMException('Storage blocked', 'SecurityError');
      original(key, value);
    });
    try {
      await fireEvent.change(select, { target: { value: 'light' } });
      const error = await navigation.findByText(/Could not save the color scheme/);
      await expect(error.closest('[role="status"]')).toBeInTheDocument();
      await expect(select).toHaveValue('dark');
      await expect(getComputedStyle(document.documentElement).colorScheme).toBe('dark');
    } finally {
      write.mockRestore();
    }
    await userEvent.selectOptions(select, 'light');
    await expect(select).toHaveValue('light');
    await expect(getComputedStyle(document.documentElement).colorScheme).toBe('light');
    localStorage.setItem(storageKey, 'dark');
    window.dispatchEvent(new StorageEvent('storage', { key: storageKey, newValue: 'dark' }));
    await waitFor(() => expect(select).toHaveValue('dark'));
    await userEvent.selectOptions(select, 'system');
    await expect(select).toHaveValue('system');
    await expect(localStorage.getItem(storageKey)).toBeNull();
    await expect(getComputedStyle(document.documentElement).colorScheme).toBe('light dark');
  },
};
