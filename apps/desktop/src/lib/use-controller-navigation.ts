import { useEffect, useState, type RefObject } from 'react';

const controls = 'button, a[href], summary, input[type="checkbox"], input[type="radio"]';
const hidden = '[inert], [hidden], [aria-hidden="true"]';
const actions = [
  { button: 12, action: 'up' },
  { button: 13, action: 'down' },
  { button: 14, action: 'left' },
  { button: 15, action: 'right' },
  { button: 0, action: 'select' },
  { button: 1, action: 'back' },
] as const;
type Action = (typeof actions)[number]['action'];
type Direction = Exclude<Action, 'select' | 'back'>;

function available(element: HTMLElement) {
  return (
    !element.closest(hidden) &&
    element.tabIndex >= 0 &&
    !element.matches(':disabled, [aria-disabled="true"]') &&
    element.getClientRects().length > 0 &&
    getComputedStyle(element).visibility === 'visible'
  );
}

function nextControl(origin: DOMRect, candidates: HTMLElement[], direction: Direction) {
  const vertical = direction === 'up' || direction === 'down';
  const forward = direction === 'down' || direction === 'right';
  const axisStart = vertical ? 'top' : 'left';
  const axisEnd = vertical ? 'bottom' : 'right';
  const crossStart = vertical ? 'left' : 'top';
  const crossEnd = vertical ? 'right' : 'bottom';
  let nearest: HTMLElement | undefined;
  let nearestAligned = false;
  let nearestScore = Infinity;
  let nearestOffset = Infinity;
  for (const candidate of candidates) {
    const rect = candidate.getBoundingClientRect();
    const gap = forward ? rect[axisStart] - origin[axisEnd] : origin[axisStart] - rect[axisEnd];
    if (gap < -1) continue;
    const aligned = rect[crossStart] < origin[crossEnd] && rect[crossEnd] > origin[crossStart];
    const offset =
      Math.abs(rect[crossStart] + rect[crossEnd] - origin[crossStart] - origin[crossEnd]) / 2;
    const score = aligned ? Math.max(0, gap) : Math.max(0, gap) + 2 * offset;
    if (nearestAligned && !aligned) continue;
    const closer = score < nearestScore || (score === nearestScore && offset < nearestOffset);
    if ((aligned && !nearestAligned) || closer) {
      nearest = candidate;
      nearestAligned = aligned;
      nearestScore = score;
      nearestOffset = offset;
    }
  }
  return nearest;
}

export function useControllerNavigation(
  shellRef: RefObject<HTMLElement | null>,
  drawerRef: RefObject<HTMLElement | null>,
  closeDrawerRef: RefObject<HTMLButtonElement | null>,
) {
  const [connected, setConnected] = useState(false);

  useEffect(() => {
    if (typeof navigator.getGamepads !== 'function') return;
    let frame = 0;
    let owner: number | undefined;
    let armed = false;
    let outlined: HTMLElement | undefined;

    const clearOutline = () => {
      outlined?.removeAttribute('data-controller-focus');
      outlined?.removeEventListener('blur', clearOutline);
      outlined = undefined;
    };
    const focus = (element: HTMLElement) => {
      clearOutline();
      element.focus({ preventScroll: true });
      if (document.activeElement === element) {
        outlined = element;
        element.setAttribute('data-controller-focus', '');
        element.addEventListener('blur', clearOutline);
        element.scrollIntoView({ block: 'nearest', inline: 'nearest' });
      }
    };
    const act = (action: Action) => {
      const active = document.activeElement;
      const drawer = drawerRef.current;
      const drawerOwnsFocus = !!drawer?.contains(active) && !drawer.closest(hidden);
      const modal = active?.closest<HTMLElement>(
        '[role="dialog"], [role="alertdialog"], dialog[open]',
      );
      const dialog = modal?.hasAttribute('data-controller-dialog') ? modal : null;
      const scope = drawerOwnsFocus ? drawer : (dialog ?? shellRef.current);
      if (!scope || scope.closest(hidden)) return;
      if (active !== document.body && !scope.contains(active)) return;
      if (modal && !drawerOwnsFocus && !dialog) return;
      if (action === 'back') {
        const close = drawerOwnsFocus
          ? closeDrawerRef.current
          : dialog?.querySelector<HTMLElement>('[data-slot="sheet-close"]');
        if (close && available(close)) close.click();
        return;
      }
      if (action === 'select') {
        if (active instanceof HTMLElement && active.matches(controls) && available(active)) {
          active.click();
        }
        return;
      }
      const candidates = Array.from(scope.querySelectorAll<HTMLElement>(controls)).filter(
        available,
      );
      // Routes and compact details can focus a region before any of its controls.
      const inside =
        active instanceof HTMLElement && scope.contains(active) && !active.matches(controls)
          ? candidates.find((candidate) => active.contains(candidate))
          : undefined;
      const next =
        inside ??
        (active instanceof HTMLElement && scope.contains(active)
          ? nextControl(active.getBoundingClientRect(), candidates, action)
          : (candidates.find((candidate) =>
              candidate.matches('[aria-current="page"], .mobile-menu'),
            ) ?? candidates[0]));
      if (next) focus(next);
    };
    const stop = () => {
      window.cancelAnimationFrame(frame);
      frame = 0;
      armed = false;
    };
    const poll = () => {
      frame = 0;
      if (document.hidden || !document.hasFocus()) {
        armed = false;
        return;
      }
      let gamepads: (Gamepad | null)[];
      try {
        gamepads = navigator.getGamepads();
      } catch {
        owner = undefined;
        armed = false;
        setConnected(false);
        return;
      }
      const standard = gamepads.filter((pad) => pad?.connected && pad.mapping === 'standard');
      const pad = standard.find((pad) => pad?.index === owner) ?? standard[0];
      if (owner !== pad?.index) {
        owner = pad?.index;
        armed = false;
        setConnected(owner !== undefined);
      }
      if (!pad) return;
      const pressed = actions.filter(({ button }) => pad.buttons[button]?.pressed);
      if (pressed.length === 0) {
        armed = true;
      } else if (armed) {
        armed = false;
        const [first, second] = pressed;
        if (first && !second) act(first.action);
      }
      frame = window.requestAnimationFrame(poll);
    };
    const wake = () => {
      if (!frame && !document.hidden && document.hasFocus()) {
        frame = window.requestAnimationFrame(poll);
      }
    };
    const onConnection = (event: GamepadEvent) => {
      if (event.gamepad?.index === owner) armed = false;
      wake();
    };
    const onVisibility = () => {
      if (document.hidden) stop();
      else wake();
    };

    window.addEventListener('gamepadconnected', onConnection);
    window.addEventListener('gamepaddisconnected', onConnection);
    window.addEventListener('focus', wake);
    window.addEventListener('blur', stop);
    document.addEventListener('visibilitychange', onVisibility);
    document.addEventListener('pointerdown', clearOutline);
    document.addEventListener('keydown', clearOutline);
    wake();
    return () => {
      stop();
      clearOutline();
      window.removeEventListener('gamepadconnected', onConnection);
      window.removeEventListener('gamepaddisconnected', onConnection);
      window.removeEventListener('focus', wake);
      window.removeEventListener('blur', stop);
      document.removeEventListener('visibilitychange', onVisibility);
      document.removeEventListener('pointerdown', clearOutline);
      document.removeEventListener('keydown', clearOutline);
    };
  }, [shellRef, drawerRef, closeDrawerRef]);

  return connected;
}
