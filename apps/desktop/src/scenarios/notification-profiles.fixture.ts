/** An in-memory stand-in for Core notification profiles, with its precedence and guarded replace. */
import { fn } from 'storybook/test';

import type { ApplicationClient } from '../lib/application-client';
import { ApplicationError } from '../lib/errors';

type Notifications = NonNullable<ApplicationClient['notificationProfiles']>;
type NotificationView = Awaited<ReturnType<Notifications['view']>>;
type SavedChoices = NonNullable<NotificationView['profile']>['choices'];
export const notificationDefaults = {
  placement: 'bottom_right',
  size: 'medium',
  badge: true,
  text: 'title_and_description',
  sound: true,
  challengeIndicators: true,
  measuredProgress: true,
  leaderboardNotices: false,
} as const;
/** Every choice inherits. */
export const noNotificationChoices = {
  placement: null,
  size: null,
  badge: null,
  text: null,
  sound: null,
  challengeIndicators: null,
  measuredProgress: null,
  leaderboardNotices: null,
} as const;
const savedNotifications = new Map<string, { choices: SavedChoices; updatedAt: string }>();
let notificationClock = 0;

/** Start each scenario with no saved notification profiles. */
export function resetNotificationProfiles() {
  savedNotifications.clear();
  notificationClock = 0;
  saveNotification.mockClear();
  listNotifications.mockClear();
}
const notificationKey = (gameId: number | null, device: string | null) =>
  `${gameId ?? 0}/${device ?? ''}`;
const notificationScope = (gameId: number | null, device: string | null) => ({
  kind:
    gameId !== null && device !== null
      ? ('game_on_device' as const)
      : gameId !== null
        ? ('game' as const)
        : device !== null
          ? ('device' as const)
          : ('everywhere' as const),
  gameId,
  device,
});
export function storeNotification(
  gameId: number | null,
  device: string | null,
  choices: SavedChoices,
) {
  const updatedAt = `2026-12-07T00:00:${String(++notificationClock).padStart(2, '0')}Z`;
  savedNotifications.set(notificationKey(gameId, device), { choices, updatedAt });
  return { scope: notificationScope(gameId, device), choices, updatedAt };
}
const notificationProfile = (gameId: number | null, device: string | null) => {
  const saved = savedNotifications.get(notificationKey(gameId, device));
  return saved ? { scope: notificationScope(gameId, device), ...saved } : null;
};
export const saveNotification = fn<Notifications['replace']>(
  async (gameId, device, choices, expectedUpdatedAt) => {
    const existing = notificationProfile(gameId, device);
    if ((existing?.updatedAt ?? null) !== expectedUpdatedAt) {
      throw new ApplicationError({
        code: 'notification_profile_changed',
        message: 'This notification profile changed after you opened it.',
      });
    }
    const full = Object.fromEntries(
      Object.keys(notificationDefaults).map((name) => [
        name,
        (choices as Record<string, unknown>)[name] ?? null,
      ]),
    ) as SavedChoices;
    if (Object.values(full).every((value) => value === null)) {
      savedNotifications.delete(notificationKey(gameId, device));
      return { scope: notificationScope(gameId, device), profile: null, removed: !!existing };
    }
    return {
      scope: notificationScope(gameId, device),
      profile: storeNotification(gameId, device, full),
      removed: false,
    };
  },
);
export const listNotifications = fn<Notifications['list']>(async () => ({
  profiles: [...savedNotifications.keys()].sort().flatMap((key) => {
    const [game, device] = key.split('/');
    const profile = notificationProfile(Number(game) || null, device || null);
    return profile ? [profile] : [];
  }),
  nextAfter: null,
}));
export const notifications: Notifications = {
  view: async (gameId, device) => {
    // Narrowest first, as Core orders the matching scopes.
    const layers = [
      notificationProfile(gameId, device),
      gameId === null ? null : notificationProfile(gameId, null),
      device === null ? null : notificationProfile(null, device),
      notificationProfile(null, null),
    ].filter((layer, index, all) => layer !== null && all.indexOf(layer) === index);
    const resolve = (name: keyof typeof notificationDefaults) => {
      const layer = layers.find((item) => item?.choices[name] !== null);
      return layer
        ? { value: layer.choices[name], source: layer.scope.kind }
        : { value: notificationDefaults[name], source: 'default' as const };
    };
    const effective = Object.fromEntries(
      Object.keys(notificationDefaults).map((name) => [
        name,
        resolve(name as keyof typeof notificationDefaults),
      ]),
    );
    return {
      profile: notificationProfile(gameId, device),
      effective: {
        ...(effective as unknown as Omit<
          NotificationView['effective'],
          'scope' | 'matchingScopes' | 'appliedToEmulator'
        >),
        scope: notificationScope(gameId, device),
        matchingScopes: layers.flatMap((layer) => (layer ? [layer.scope] : [])),
        appliedToEmulator: false,
      },
    };
  },
  list: listNotifications,
  presets: async () => [
    {
      preset: 'quiet_story',
      choices: {
        placement: null,
        size: null,
        badge: true,
        text: 'title_only',
        sound: false,
        challengeIndicators: false,
        measuredProgress: false,
        leaderboardNotices: false,
      },
    },
  ],
  replace: saveNotification,
};
