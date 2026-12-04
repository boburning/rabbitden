import type { Meta, StoryObj } from '@storybook/react-vite';

// Temporary negative control: remove after the hosted accessibility gate rejects it.
const meta = {
  render: () => (
    <p style={{ color: '#fff', backgroundColor: '#fff' }}>Accessibility gate verification</p>
  ),
} satisfies Meta;
export default meta;

export const LowContrast: StoryObj<typeof meta> = {};
