import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, fireEvent, spyOn, waitFor, within } from 'storybook/test';

import { ApplicationScenario } from './ApplicationScenario';
import { createLibraryScenario, createScanActivityScenario } from './library-scenarios';

const meta = {
  component: ApplicationScenario,
  args: { scenario: 'offline' },
} satisfies Meta<typeof ApplicationScenario>;
export default meta;
type Story = StoryObj<typeof meta>;

const storageKey = 'rabbitden.color-scheme';
const motionStorageKey = 'rabbitden.reduce-motion';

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

export const ReduceMotionDuringAScan: Story = {
  args: { client: createScanActivityScenario(true) },
  beforeEach: () => {
    const saved = localStorage.getItem(motionStorageKey);
    localStorage.removeItem(motionStorageKey);
    return () => {
      if (saved === null) localStorage.removeItem(motionStorageKey);
      else localStorage.setItem(motionStorageKey, saved);
    };
  },
  play: async ({ canvas, userEvent }) => {
    const sidebar = within(
      await canvas.findByRole('complementary', { name: 'Application navigation' }),
    );
    await userEvent.click(sidebar.getByText('Appearance'));
    const setting = sidebar.getByRole('checkbox', { name: 'Reduce motion' });
    const indicator = await canvas.findByRole('progressbar', { name: 'Scanning local files' });
    await expect(setting).not.toBeChecked();
    setting.focus();
    await userEvent.keyboard(' ');
    await expect(setting).toBeChecked();
    await expect(setting).toHaveFocus();
    await expect(localStorage.getItem(motionStorageKey)).toBe('true');
    await expect(getComputedStyle(indicator).animationName).toBe('none');
    await expect(indicator).toBeVisible();
    await expect(indicator).not.toHaveAttribute('value');

    const remove = localStorage.removeItem.bind(localStorage);
    const blocked = spyOn(Storage.prototype, 'removeItem').mockImplementation((key) => {
      if (key === motionStorageKey) throw new DOMException('Storage blocked', 'SecurityError');
      remove(key);
    });
    try {
      await userEvent.keyboard(' ');
      await expect(await sidebar.findByText(/Could not save the motion preference/)).toBeVisible();
      await expect(setting).toBeChecked();
      await expect(getComputedStyle(indicator).animationName).toBe('none');
      await expect(setting).toHaveFocus();
      const get = localStorage.getItem.bind(localStorage);
      const blockedRead = spyOn(Storage.prototype, 'getItem').mockImplementation((key) => {
        if (key === motionStorageKey) throw new DOMException('Storage blocked', 'SecurityError');
        return get(key);
      });
      try {
        await fireEvent(window, new StorageEvent('storage', { key: motionStorageKey }));
        await expect(setting).toBeChecked();
        await expect(getComputedStyle(indicator).animationName).toBe('none');
        await expect(sidebar.getByText(/Could not save the motion preference/)).toBeVisible();
      } finally {
        blockedRead.mockRestore();
      }
    } finally {
      blocked.mockRestore();
    }
    await userEvent.keyboard(' ');
    await expect(setting).not.toBeChecked();
    await expect(localStorage.getItem(motionStorageKey)).toBeNull();
    await expect(
      sidebar.queryByText(/Could not save the motion preference/),
    ).not.toBeInTheDocument();
    await expect(indicator).toBeVisible();
  },
};

const contrastStorageKey = 'rabbitden.increase-contrast';

export const IncreaseContrastWithTheKeyboard: Story = {
  beforeEach: () => {
    const saved = localStorage.getItem(contrastStorageKey);
    localStorage.removeItem(contrastStorageKey);
    return () => {
      if (saved === null) localStorage.removeItem(contrastStorageKey);
      else localStorage.setItem(contrastStorageKey, saved);
    };
  },
  play: async ({ canvas, userEvent }) => {
    await canvas.findByRole('complementary', { name: 'Application navigation' });
    await userEvent.click(canvas.getByText('Appearance'));
    const setting = canvas.getByRole('checkbox', { name: 'Increase contrast' });
    const motion = canvas.getByRole('checkbox', { name: 'Reduce motion' });
    const wasReducingMotion = (motion as HTMLInputElement).checked;
    const root = document.documentElement;

    await expect(setting).not.toBeChecked();
    setting.focus();
    const set = localStorage.setItem.bind(localStorage);
    const blocked = spyOn(Storage.prototype, 'setItem').mockImplementation((key, value) => {
      if (key === contrastStorageKey) throw new DOMException('Storage blocked', 'SecurityError');
      set(key, value);
    });
    try {
      await userEvent.keyboard(' ');
      const error = await canvas.findByText(/Could not save the contrast preference/);
      await expect(error.closest('[role="status"]')).toBeInTheDocument();
      await expect(setting).toHaveAccessibleDescription(/Could not save the contrast preference/);
      await expect(setting).not.toBeChecked();
      await expect(root).not.toHaveAttribute('data-increase-contrast');
    } finally {
      blocked.mockRestore();
    }
    await userEvent.keyboard(' ');
    await expect(setting).toBeChecked();
    await expect(setting).toHaveFocus();
    await expect(localStorage.getItem(contrastStorageKey)).toBe('true');
    await expect(root).toHaveAttribute('data-increase-contrast');
    await expect((motion as HTMLInputElement).checked).toBe(wasReducingMotion);
    await expect(canvas.queryByText(/Could not save the contrast preference/)).toBeNull();

    localStorage.removeItem(contrastStorageKey);
    await fireEvent(window, new StorageEvent('storage', { key: contrastStorageKey }));
    await expect(setting).not.toBeChecked();
    await expect(root).not.toHaveAttribute('data-increase-contrast');
  },
};

const textStorageKey = 'rabbitden.larger-text';

const offlineLibrary = createLibraryScenario('offline');

export const KeepLargerTextOnThisDevice: Story = {
  args: {
    client: {
      ...offlineLibrary,
      readCapabilities: async () => ({
        ...(await offlineLibrary.readCapabilities()),
        raWebApiCredentials: true,
      }),
    },
  },
  beforeEach: () => {
    const saved = localStorage.getItem(textStorageKey);
    localStorage.removeItem(textStorageKey);
    return () => {
      if (saved === null) localStorage.removeItem(textStorageKey);
      else localStorage.setItem(textStorageKey, saved);
    };
  },
  play: async ({ canvas, userEvent }) => {
    await canvas.findByRole('complementary', { name: 'Application navigation' });
    await userEvent.click(canvas.getByText('Appearance'));
    const setting = canvas.getByRole('checkbox', { name: 'Larger text' });
    const heading = canvas.getByRole('heading', { level: 1 });
    const normal = Number.parseFloat(getComputedStyle(heading).fontSize);
    await expect(setting).not.toBeChecked();
    setting.focus();

    const set = localStorage.setItem.bind(localStorage);
    const blocked = spyOn(Storage.prototype, 'setItem').mockImplementation((key, value) => {
      if (key === textStorageKey) throw new DOMException('Storage blocked', 'SecurityError');
      set(key, value);
    });
    try {
      await userEvent.keyboard(' ');
      await expect(await canvas.findByText(/Could not save the text size/)).toBeVisible();
      await expect(setting).not.toBeChecked();
      await expect(Number.parseFloat(getComputedStyle(heading).fontSize)).toBe(normal);
    } finally {
      blocked.mockRestore();
    }

    await userEvent.keyboard(' ');
    await expect(setting).toBeChecked();
    await expect(setting).toHaveFocus();
    await expect(localStorage.getItem(textStorageKey)).toBe('true');
    await expect(Number.parseFloat(getComputedStyle(heading).fontSize)).toBe(normal * 1.25);
    await expect(canvas.getByRole('link', { name: /^RetroAchievements$/ })).toBeVisible();
    await userEvent.keyboard(' ');
    await expect(setting).not.toBeChecked();
    await expect(localStorage.getItem(textStorageKey)).toBeNull();
    await expect(Number.parseFloat(getComputedStyle(heading).fontSize)).toBe(normal);
  },
};

const compactRowsStorageKey = 'rabbitden.compact-file-rows';

export const ShowMoreScannedFilesAtOnce: Story = {
  beforeEach: () => {
    const saved = localStorage.getItem(compactRowsStorageKey);
    localStorage.removeItem(compactRowsStorageKey);
    return () => {
      if (saved === null) localStorage.removeItem(compactRowsStorageKey);
      else localStorage.setItem(compactRowsStorageKey, saved);
    };
  },
  play: async ({ canvas, userEvent }) => {
    const file = await canvas.findByRole('button', { name: /^Pocket Circuit\.gb/ });
    const normalHeight = file.getBoundingClientRect().height;
    const textSize = getComputedStyle(file.querySelector('strong') ?? file).fontSize;
    await userEvent.click(canvas.getByText('Appearance'));
    const setting = canvas.getByRole('checkbox', { name: 'Compact file rows' });
    await expect(setting).not.toBeChecked();
    setting.focus();
    await userEvent.keyboard(' ');
    await expect(setting).toHaveFocus();
    await expect(localStorage.getItem(compactRowsStorageKey)).toBe('true');
    await expect(file.getBoundingClientRect().height).toBeLessThan(normalHeight);
    await expect(file.getBoundingClientRect().height).toBeGreaterThanOrEqual(44);
    await expect(getComputedStyle(file.querySelector('strong') ?? file).fontSize).toBe(textSize);

    await userEvent.keyboard(' ');
    await expect(setting).not.toBeChecked();
    await expect(localStorage.getItem(compactRowsStorageKey)).toBeNull();
    await expect(file.getBoundingClientRect().height).toBe(normalHeight);
    file.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByRole('heading', { name: 'Pocket Circuit.gb' })).toBeVisible();
  },
};
