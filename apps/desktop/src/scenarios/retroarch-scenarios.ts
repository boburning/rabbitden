import { expect, screen, waitFor, within } from 'storybook/test';

export function findRetroArchLaunchReview() {
  return screen.findByRole('dialog', { name: 'Review RetroArch launch' });
}

export async function confirmRetroArchLaunch(user: { click(element: Element): Promise<void> }) {
  const review = await findRetroArchLaunchReview();
  await user.click(within(review).getByRole('button', { name: 'Start RetroArch' }));
  await waitFor(() => expect(review).not.toBeInTheDocument());
}
