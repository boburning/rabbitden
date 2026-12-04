import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, fn } from 'storybook/test';

import { createFixtureClient, type ApplicationClient } from '../lib/application-client';
import { ApplicationError } from '../lib/errors';
import { emptyLibrary } from '../lib/library-state';
import { ApplicationScenario } from './ApplicationScenario';

const meta = {
  component: ApplicationScenario,
  args: { scenario: 'offline', initialEntry: '/retroachievements' },
} satisfies Meta<typeof ApplicationScenario>;
export default meta;
type Story = StoryObj<typeof meta>;
type Credentials = NonNullable<ApplicationClient['retroAchievementsCredentials']>;

const invalidKey = 'spaces are invalid';
const rejectedInput = fn<(matchesExpected: boolean) => void>();
const store: Credentials['store'] = async (key) => {
  rejectedInput(key === invalidKey);
  throw new ApplicationError({
    code: 'invalid_credential_input',
    message: 'Enter one Web API key without spaces or line breaks',
  });
};
const remove = fn<Credentials['remove']>(async () => 'absent');
const fixture = createFixtureClient('ra-key-setup', emptyLibrary);
const client: ApplicationClient = {
  ...fixture,
  environment: 'fixture',
  readCapabilities: async () => ({
    ...(await fixture.readCapabilities()),
    raWebApiCredentials: true,
  }),
  retroAchievementsCredentials: { status: async () => 'stored', store, remove },
};

export const RejectedReplacementPreservesStoredKey: Story = {
  args: { client },
  beforeEach: () => {
    rejectedInput.mockClear();
    remove.mockClear();
  },
  play: async ({ canvas, userEvent }) => {
    await expect(await canvas.findByText('A key is stored on this device.')).toBeVisible();
    const field = canvas.getByLabelText('New Web API key');
    await expect(field).toHaveAttribute('type', 'password');
    await expect(field).toHaveValue('');
    field.focus();
    await userEvent.paste(invalidKey);
    canvas.getByRole('button', { name: 'Save key' }).focus();
    await userEvent.keyboard('{Enter}');
    await expect(
      await canvas.findByText('Enter one Web API key without spaces or line breaks'),
    ).toBeVisible();
    await expect(field).toHaveAttribute('aria-invalid', 'true');
    await expect(field).toHaveValue('');
    await expect(field).toHaveFocus();
    await expect(rejectedInput).toHaveBeenCalledTimes(1);
    await expect(rejectedInput).toHaveBeenCalledWith(true);
    await expect(canvas.getByText('A key is stored on this device.')).toBeVisible();

    const removeButton = canvas.getByRole('button', { name: 'Remove stored key' });
    removeButton.focus();
    await userEvent.keyboard('{Enter}');
    await expect(await canvas.findByText('Web API key removed.')).toBeVisible();
    await expect(canvas.getByText('No key is stored on this device.')).toBeVisible();
    await expect(remove).toHaveBeenCalledTimes(1);
    await expect(removeButton).toHaveFocus();
  },
};
