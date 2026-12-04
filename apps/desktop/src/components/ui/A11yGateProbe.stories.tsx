import type { Meta, StoryObj } from '@storybook/react-vite';
import { createElement } from 'react';

// Temporary negative control: remove after the hosted accessibility gate rejects it.
const meta = {
  render: () => createElement('button', { type: 'button', style: { width: 48, height: 48 } }),
} satisfies Meta;
export default meta;

export const MissingName: StoryObj<typeof meta> = {};
