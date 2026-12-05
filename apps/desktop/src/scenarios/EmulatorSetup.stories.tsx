import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect } from 'storybook/test';

import { createFixtureClient, type ApplicationClient } from '../lib/application-client';
import { emptyLibrary } from '../lib/library-state';
import { ApplicationScenario } from './ApplicationScenario';

type SetupClient = NonNullable<ApplicationClient['retroArchSetup']>;
const program = 'C:\\Example\\RetroArch\\retroarch.exe';
const unqualifiedCore = 'C:\\Example\\Downloads\\fceumm_libretro.dll';
const qualifiedCore = 'C:\\Example\\Release\\fceumm_libretro.dll';

function setupFixture(): ApplicationClient {
  const fixture = createFixtureClient('emulator-setup', emptyLibrary);
  let corePicks = 0;
  const saved = new Map<
    Parameters<SetupClient['readSaved']>[0],
    Parameters<SetupClient['save']>[0]
  >();
  const check: SetupClient['check'] = async (_, core) =>
    core === qualifiedCore
      ? { state: 'qualified', retroarchVersion: '1.22.2' }
      : {
          state: 'unqualified_build',
          retroarchVersion: '1.22.2',
          executableMatches: true,
          coreMatches: false,
        };
  return {
    ...fixture,
    environment: 'fixture',
    readCapabilities: async () => ({ ...(await fixture.readCapabilities()), retroarchSetup: true }),
    retroArchSetup: {
      readActiveWindow: async () => null,
      readRecentPlay: async () => null,
      returnToWindow: async () => 'unavailable',
      exportSave: async () => null,
      exportRecovery: async () => null,
      compareSave: async () => null,
      selectFile: async (kind) => {
        if (kind === 'executable') return program;
        corePicks += 1;
        return corePicks === 1 ? unqualifiedCore : qualifiedCore;
      },
      check,
      readSaved: async (system) => saved.get(system) ?? null,
      readRecovery: async () => ({ files: [], truncated: false, changed: 0, unreadable: 0 }),
      readHistory: async () => ({ snapshots: [], nextBefore: null }),
      readCheckpoint: async () => null,
      save: async (files, system) => {
        const result = await check(files.executable, files.core, system);
        if (result.state === 'qualified') saved.set(system, files);
        return result;
      },
      play: async () => ({ state: 'unsupported_platform' }),
    },
  };
}

const meta = {
  component: ApplicationScenario,
  args: { scenario: 'offline', initialEntry: '/emulators' },
} satisfies Meta<typeof ApplicationScenario>;
export default meta;
type Story = StoryObj<typeof meta>;

export const CheckSelectedFiles: Story = {
  render: (args) => <ApplicationScenario {...args} client={setupFixture()} />,
  play: async ({ canvas, userEvent }) => {
    await expect(await canvas.findByRole('link', { name: 'Emulators' })).toHaveAttribute(
      'aria-current',
      'page',
    );
    const check = await canvas.findByRole('button', { name: 'Check setup' });
    await expect(check).toBeDisabled();
    await userEvent.click(canvas.getByRole('button', { name: 'Choose RetroArch' }));
    await userEvent.click(canvas.getByRole('button', { name: 'Choose FCEUmm' }));
    check.focus();
    await userEvent.keyboard('{Enter}');
    const incorrect = 'Choose FCEUmm from the RetroArch 1.22.2 Windows x64 core archive.';
    await expect(await canvas.findByText(incorrect)).toBeVisible();
    await expect(check).toHaveFocus();
    await userEvent.click(canvas.getByRole('button', { name: 'Choose FCEUmm' }));
    await expect(await canvas.findByText(qualifiedCore)).toBeVisible();
    await expect(canvas.queryByText(incorrect)).not.toBeInTheDocument();
    await userEvent.click(check);
    await expect(
      await canvas.findByText(
        'RetroArch 1.22.2 and FCEUmm match the files qualified for NES and Famicom play.',
      ),
    ).toBeVisible();
    const save = canvas.getByRole('button', { name: 'Save setup' });
    save.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText('RetroArch setup saved on this device.')).toBeVisible();
    await expect(save).toHaveFocus();
    const system = canvas.getByRole('combobox', { name: 'System' });
    await userEvent.selectOptions(system, 'game_boy');
    await expect(await canvas.findByRole('button', { name: 'Choose Gambatte' })).toBeVisible();
    await expect(canvas.getByText('No core selected')).toBeVisible();
    await expect(canvas.getByRole('button', { name: 'Save setup' })).toBeDisabled();
    await userEvent.selectOptions(system, 'nes_famicom');
    await expect(await canvas.findByText(qualifiedCore)).toBeVisible();
  },
};

export const BrowserPreview: Story = {
  args: { client: createFixtureClient('emulator-preview', emptyLibrary) },
  play: async ({ canvas }) => {
    await expect(
      await canvas.findByText('To check your RetroArch files, open RAbbitDen on Windows x64.'),
    ).toBeVisible();
    await expect(
      canvas.queryByRole('button', { name: 'Choose RetroArch' }),
    ).not.toBeInTheDocument();
  },
};
