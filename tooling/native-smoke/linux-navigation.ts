import assert from 'node:assert/strict';
import type { TestContext } from 'node:test';

import { createNativeFixture } from './linux-fixture.ts';

export async function compactNavigation(t: TestContext) {
  const { folder, runCli, start } = await createNativeFixture(t);
  runCli('scan', folder);
  const activeSession = await start();
  await activeSession.$('button*=fixture.nes').waitForDisplayed();
  await activeSession.setWindowSize(620, 540);
  const menu = activeSession.$('button[aria-label="Open navigation"]');
  await menu.waitForDisplayed();
  const compactFits = () =>
    activeSession.execute(
      () =>
        window.innerWidth < 700 &&
        window.innerHeight < 600 &&
        document.documentElement.scrollWidth <= window.innerWidth,
    );
  assert(await compactFits(), 'The compact Library window exceeded its viewport');
  await activeSession.execute(
    (button: unknown) => {
      if (!(button instanceof HTMLElement)) throw new Error('The navigation control was missing');
      button.focus();
    },
    await menu.getElement(),
  );
  await activeSession.keys(['Enter']);
  const drawer = activeSession.$('.mobile-sidebar');
  const drawerHasFocus = () =>
    activeSession.execute(() => document.activeElement?.classList.contains('mobile-nav-close'));
  await drawer.waitForDisplayed();
  await activeSession.waitUntil(drawerHasFocus);
  await activeSession.keys(['Escape']);
  await drawer.waitForDisplayed({ reverse: true });
  assert(
    await activeSession.execute(() => document.activeElement?.classList.contains('mobile-menu')),
  );
  await activeSession.keys(['Enter']);
  await activeSession.waitUntil(drawerHasFocus);
  const drawerElement = await drawer.getElement();
  const recoveryLink = await drawerElement
    .$('nav.primary-navigation a[href="/#/recovery"]')
    .getElement();
  assert(recoveryLink.elementId, 'The compact drawer is missing its Recovery link');
  const drawerFocusId = async () => {
    const focused = await activeSession.$(await activeSession.getActiveElement()).getElement();
    const inside = await activeSession.execute(
      (panel, element) => panel.contains(element) && document.activeElement === element,
      drawerElement,
      focused,
    );
    assert(inside, 'Keyboard focus left the compact drawer before reaching Recovery');
    return focused.elementId;
  };
  let focusedId = await drawerFocusId();
  const visited = new Set([focusedId]);
  const deadline = performance.now() + (activeSession.options.waitforTimeout ?? 5000);
  while (focusedId !== recoveryLink.elementId) {
    await activeSession.keys(['Tab']);
    focusedId = await drawerFocusId();
    assert(!visited.has(focusedId), 'Keyboard focus cycled in the compact drawer before Recovery');
    assert(performance.now() < deadline, 'Keyboard focus did not reach Recovery in time');
    visited.add(focusedId);
  }
  await activeSession.keys(['Enter']);
  await activeSession.$('h1=Workspace recovery').waitForDisplayed();
  await drawer.waitForDisplayed({ reverse: true });
  await activeSession.waitUntil(() =>
    activeSession.execute(() => {
      const heading = document.querySelector('main h1');
      if (!heading || document.activeElement !== heading) return false;
      const bounds = heading.getBoundingClientRect();
      return bounds.top >= 0 && bounds.bottom <= window.innerHeight;
    }),
  );
  assert(await compactFits(), 'The compact Recovery window exceeded its viewport');

  await menu.click();
  await activeSession.waitUntil(drawerHasFocus);
  await activeSession.execute(() => window.history.back());
  await drawer.waitForDisplayed({ reverse: true });
  await activeSession.waitUntil(() =>
    activeSession.execute(
      () => document.activeElement?.matches('main h1') && document.title === 'Library | RAbbitDen',
    ),
  );
  await activeSession.execute(() => window.history.forward());
  await activeSession.waitUntil(() =>
    activeSession.execute(
      () =>
        document.activeElement?.matches('main h1') &&
        document.title === 'Workspace recovery | RAbbitDen',
    ),
  );
  console.log('The compact native window reached Library and Recovery with keyboard drawer focus.');
}
