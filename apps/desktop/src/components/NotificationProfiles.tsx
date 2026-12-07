import {
  type InfiniteData,
  type UseInfiniteQueryResult,
  useInfiniteQuery,
  useIsMutating,
  useMutation,
  useQuery,
  useQueryClient,
} from '@tanstack/react-query';
import { useEffect, useId, useRef, useState } from 'react';

import { ApplicationError, errorMessage } from '../lib/errors';
import type {
  NotificationProfilePage,
  NotificationProfilesClient,
  NotificationProfileView,
} from '../lib/library-queries';
import { Button } from './ui/button';
import { Input } from './ui/input';
import { NativeSelect } from './ui/native-select';

type Scope = { gameId: number | null; device: string | null };
type Effective = NotificationProfileView['effective'];
type Choices = NonNullable<NotificationProfileView['profile']>['choices'];
type NotificationPlacement = Effective['placement']['value'];
type NotificationSize = Effective['size']['value'];
type NotificationText = Effective['text']['value'];
type NotificationChoiceSource = Effective['size']['source'];
type Draft = { choices: Choices; expectedUpdatedAt: string | null };
type Write = Draft & { scope: Scope };
type Preset = Awaited<ReturnType<NotificationProfilesClient['presets']>>[number]['preset'];
type ChoiceName = keyof Choices;

const EVERYWHERE: Scope = { gameId: null, device: null };
const MAX_GAME_ID = 4_294_967_295;

const placements: Record<NotificationPlacement, string> = {
  top_left: 'Top left',
  top_center: 'Top center',
  top_right: 'Top right',
  bottom_left: 'Bottom left',
  bottom_center: 'Bottom center',
  bottom_right: 'Bottom right',
};
const sizes: Record<NotificationSize, string> = {
  small: 'Small',
  medium: 'Medium',
  large: 'Large',
};
const texts: Record<NotificationText, string> = {
  title_and_description: 'Title and description',
  title_only: 'Title only',
  hidden: 'Hidden',
};
const switches = { true: 'On', false: 'Off' } as const;
const sources: Record<NotificationChoiceSource, string> = {
  default: 'Default',
  everywhere: 'Everywhere profile',
  device: 'Device profile',
  game: 'Game profile',
  game_on_device: 'Game-on-device profile',
};
const presetNames: Record<Preset, string> = {
  quiet_story: 'Quiet story',
  achievement_hunt: 'Achievement hunt',
  leaderboard_session: 'Leaderboard session',
};

const rows: { name: ChoiceName; label: string; options: Record<string, string> }[] = [
  { name: 'placement', label: 'Placement', options: placements },
  { name: 'size', label: 'Size', options: sizes },
  { name: 'badge', label: 'Badge', options: switches },
  { name: 'text', label: 'Text', options: texts },
  { name: 'sound', label: 'Sound', options: switches },
  { name: 'challengeIndicators', label: 'Challenge indicators', options: switches },
  { name: 'measuredProgress', label: 'Measured progress', options: switches },
  { name: 'leaderboardNotices', label: 'Leaderboard notices', options: switches },
];

const empty: Choices = {
  placement: null,
  size: null,
  badge: null,
  text: null,
  sound: null,
  challengeIndicators: null,
  measuredProgress: null,
  leaderboardNotices: null,
};

function scopeLabel({ gameId, device }: Scope) {
  if (gameId !== null && device !== null) return `Game ${gameId} on ${device}`;
  if (gameId !== null) return `Game ${gameId}`;
  if (device !== null) return `Device ${device}`;
  return 'Everywhere';
}

function optionLabel(row: (typeof rows)[number], value: string | boolean) {
  return row.options[String(value)] ?? String(value);
}

function isChanged(error: unknown) {
  return error instanceof ApplicationError && error.code === 'notification_profile_changed';
}

function readGameId(value: string): number | null | undefined {
  const text = value.trim();
  if (text === '') return null;
  if (!/^\d+$/.test(text)) return undefined;
  const id = Number(text);
  return id >= 1 && id <= MAX_GAME_ID ? id : undefined;
}

/**
 * Saved notification profiles. These are local preferences only.
 * With `gameId`, the section edits that game's profiles only, as on its Game page.
 */
export function NotificationProfiles({
  clientId,
  gameId: fixedGame = null,
  service,
}: {
  clientId: string;
  gameId?: number | null;
  service: NotificationProfilesClient;
}) {
  const id = useId();
  const queryClient = useQueryClient();
  const gameScope = fixedGame !== null;
  const [scope, setScope] = useState<Scope>(
    gameScope ? { gameId: fixedGame, device: null } : EVERYWHERE,
  );
  const label = (target: Scope, inSentence = false) => {
    if (!gameScope) return scopeLabel(target);
    const game = inSentence ? 'this game' : 'This game';
    return target.device === null ? game : `${game} on ${target.device}`;
  };
  const [draft, setDraft] = useState<Draft | null>(null);
  const [gameIdError, setGameIdError] = useState(false);
  const [preset, setPreset] = useState<Preset | ''>('');
  const [filled, setFilled] = useState<Preset | null>(null);
  const gameInput = useRef<HTMLInputElement>(null);
  const deviceInput = useRef<HTMLInputElement>(null);
  const draftHeading = useRef<HTMLHeadingElement>(null);
  const editButton = useRef<HTMLButtonElement>(null);
  // Move focus after the focused control unmounts, so keyboard and controller users keep their place.
  const pendingFocus = useRef<'draft' | 'actions' | null>(null);
  const allKey = ['notification-profiles', clientId] as const;
  const viewKey = [...allKey, 'view', scope.gameId, scope.device] as const;
  const mutationKey = [...allKey, 'save'] as const;
  const busy = useIsMutating({ mutationKey, exact: true }) > 0;
  const view = useQuery({
    queryKey: viewKey,
    queryFn: () => service.view(scope.gameId, scope.device),
    networkMode: 'always',
    retry: false,
  });
  const presets = useQuery({
    queryKey: [...allKey, 'presets'],
    queryFn: service.presets,
    enabled: draft !== null,
    staleTime: Infinity,
    networkMode: 'always',
    retry: false,
  });
  const saved = useInfiniteQuery({
    queryKey: [...allKey, 'list'],
    queryFn: ({ pageParam }) => service.list(pageParam),
    initialPageParam: null as string | null,
    // The Game page edits one game; the RetroAchievements screen lists every profile.
    enabled: !gameScope,
    getNextPageParam: (last) => last.nextAfter ?? undefined,
    networkMode: 'always',
    retry: false,
  });
  const write = useMutation({
    mutationKey,
    mutationFn: ({ scope, choices, expectedUpdatedAt }: Write) =>
      service.replace(scope.gameId, scope.device, choices, expectedUpdatedAt),
    networkMode: 'always',
    retry: false,
    onSuccess: () => {
      pendingFocus.current = 'actions';
      setDraft(null);
    },
    // Refresh after a refusal too, so the saved profile is visible beside the kept draft.
    onSettled: () => queryClient.invalidateQueries({ queryKey: allKey }),
  });
  const current: NotificationProfileView | undefined = view.isSuccess ? view.data : undefined;
  const profile = current?.profile ?? null;
  const available = () => !queryClient.isMutating({ mutationKey, exact: true });

  useEffect(() => {
    const target = pendingFocus.current === 'draft' ? draftHeading : editButton;
    if (pendingFocus.current && target.current) {
      target.current.focus();
      pendingFocus.current = null;
    }
  });

  function showScope(next: Scope) {
    if (gameInput.current) gameInput.current.value = next.gameId?.toString() ?? '';
    if (deviceInput.current) deviceInput.current.value = next.device ?? '';
    setGameIdError(false);
  }

  function open(next: Scope) {
    pendingFocus.current = null;
    write.reset();
    setDraft(null);
    setScope(next);
  }

  function edit() {
    if (!current) return;
    write.reset();
    // The draft belongs to the open profile, so show its scope in the read-only fields.
    showScope(scope);
    setPreset('');
    setFilled(null);
    pendingFocus.current = 'draft';
    setDraft({
      choices: { ...empty, ...profile?.choices },
      expectedUpdatedAt: profile?.updatedAt ?? null,
    });
  }

  function setChoice(name: ChoiceName, value: string) {
    if (!draft) return;
    let next: Choices[ChoiceName];
    if (value === 'inherit') next = null;
    else if (value === 'true' || value === 'false') next = value === 'true';
    else next = value as Choices[ChoiceName];
    setDraft({ ...draft, choices: { ...draft.choices, [name]: next } });
  }

  function applyPreset() {
    const chosen = presets.data?.find((item) => item.preset === preset);
    if (!draft || !chosen) return;
    const values = Object.entries(chosen.choices).filter(([, value]) => value !== null);
    setDraft({ ...draft, choices: { ...draft.choices, ...Object.fromEntries(values) } });
    setFilled(chosen.preset);
  }

  const describedBy = gameIdError ? `${id}-scope-help ${id}-game-error` : `${id}-scope-help`;

  return (
    <section className="ra-setup-form notification-profiles" aria-labelledby={`${id}-heading`}>
      <h2 id={`${id}-heading`}>Achievement notifications</h2>
      <p id={`${id}-not-applied`}>
        RAbbitDen saves these choices. It does not apply them to an emulator or to
        RetroAchievements.
      </p>

      <form
        aria-labelledby={`${id}-scope-heading`}
        method="get"
        onSubmit={(event) => {
          event.preventDefault();
          const gameId = gameScope ? fixedGame : readGameId(gameInput.current?.value ?? '');
          if (gameId === undefined) {
            setGameIdError(true);
            gameInput.current?.focus();
            return;
          }
          const device = deviceInput.current?.value.trim() ?? '';
          open({ gameId, device: device === '' ? null : device });
        }}
      >
        <h3 id={`${id}-scope-heading`}>Notification profile</h3>
        <p id={`${id}-scope-help`}>
          {gameScope
            ? 'For this game on every device, leave the device name empty. Each choice comes from the most specific saved profile: this game on the device, then this game, then the device, then Everywhere.'
            : 'Leave both fields empty for Everywhere. Each choice comes from the most specific saved profile: game on device, then game, then device, then Everywhere.'}
        </p>
        <div className={gameScope ? undefined : 'notification-scope'}>
          {!gameScope && (
            <div className="ra-setup-field">
              <label htmlFor={`${id}-game`}>RetroAchievements game ID</label>
              <Input
                id={`${id}-game`}
                name="game"
                ref={gameInput}
                inputMode="numeric"
                autoComplete="off"
                spellCheck={false}
                readOnly={draft !== null}
                aria-invalid={gameIdError || undefined}
                aria-describedby={describedBy}
                onInput={() => setGameIdError(false)}
              />
            </div>
          )}
          <div className="ra-setup-field">
            <label htmlFor={`${id}-device`}>Device name</label>
            <Input
              id={`${id}-device`}
              name="device"
              ref={deviceInput}
              maxLength={64}
              autoComplete="off"
              autoCapitalize="none"
              spellCheck={false}
              readOnly={draft !== null}
              aria-describedby={`${id}-scope-help`}
            />
          </div>
        </div>
        {gameIdError && (
          <p id={`${id}-game-error`} role="alert">
            Enter a game ID from 1 to {MAX_GAME_ID}, or leave it empty.
          </p>
        )}
        <div className="ra-setup-actions">
          <Button
            type="submit"
            variant="secondary"
            disabled={draft !== null || busy}
            focusableWhenDisabled
          >
            Open profile
          </Button>
        </div>
      </form>

      <h3>{label(scope)}</h3>
      {view.isPending && <p role="status">Checking saved notification choices…</p>}
      {view.isError && (
        <div role="status">
          <p>Could not read this profile. {errorMessage(view.error)}</p>
          <Button
            type="button"
            variant="link"
            disabled={view.isFetching}
            focusableWhenDisabled
            onClick={() => void view.refetch()}
          >
            Check the profile again
          </Button>
        </div>
      )}
      {current && (
        <>
          <p>
            {profile
              ? 'This profile is saved. Choices it does not set come from a broader profile.'
              : 'No profile is saved here. Every choice comes from a broader profile or the default.'}
          </p>
          <dl className="notification-effective">
            {rows.map((row) => {
              const choice = current.effective[row.name];
              return (
                <div key={row.name}>
                  <dt>{row.label}</dt>
                  <dd>
                    {optionLabel(row, choice.value)}
                    <span className="notification-source"> · {sources[choice.source]}</span>
                  </dd>
                </div>
              );
            })}
          </dl>
        </>
      )}

      {current && !draft && (
        <div className="ra-setup-actions">
          <Button
            ref={editButton}
            type="button"
            disabled={busy}
            focusableWhenDisabled
            onClick={edit}
          >
            {profile ? 'Edit profile' : 'Create profile'}
          </Button>
          {profile && (
            <Button
              type="button"
              variant="secondary"
              disabled={busy}
              focusableWhenDisabled
              onClick={() => {
                if (available()) {
                  write.mutate({ scope, choices: empty, expectedUpdatedAt: profile.updatedAt });
                }
              }}
            >
              Remove profile
            </Button>
          )}
        </div>
      )}

      {draft && (
        <form
          aria-labelledby={`${id}-draft-heading`}
          aria-describedby={`${id}-not-applied`}
          method="post"
          onSubmit={(event) => {
            event.preventDefault();
            if (available()) write.mutate({ ...draft, scope });
          }}
        >
          <h3 id={`${id}-draft-heading`} tabIndex={-1} ref={draftHeading}>
            Draft for {label(scope, true)}
          </h3>
          <div className="ra-setup-field">
            <label htmlFor={`${id}-preset`}>Preset</label>
            <div className="ra-setup-actions">
              <NativeSelect
                id={`${id}-preset`}
                name="preset"
                value={preset}
                disabled={!presets.isSuccess}
                aria-describedby={`${id}-preset-help`}
                onChange={(event) => {
                  const chosen = presets.data?.find(
                    (item) => item.preset === event.currentTarget.value,
                  );
                  setPreset(chosen?.preset ?? '');
                }}
              >
                <option value="" disabled>
                  {presets.isError ? 'Presets unavailable' : 'Choose a preset'}
                </option>
                {presets.data?.map((item) => (
                  <option key={item.preset} value={item.preset}>
                    {presetNames[item.preset]}
                  </option>
                ))}
              </NativeSelect>
              <Button
                type="button"
                variant="secondary"
                disabled={preset === ''}
                focusableWhenDisabled
                onClick={applyPreset}
              >
                Fill from preset
              </Button>
            </div>
            <p id={`${id}-preset-help`}>
              A preset fills the content choices in this draft. Placement and size stay as they are.
            </p>
            {presets.isError && (
              <Button
                type="button"
                variant="link"
                disabled={presets.isFetching}
                focusableWhenDisabled
                onClick={() => void presets.refetch()}
              >
                Load presets again
              </Button>
            )}
          </div>
          <fieldset className="notification-choices">
            <legend>Choices for this profile</legend>
            {rows.map((row) => {
              const value = draft.choices[row.name];
              return (
                <div className="ra-setup-field" key={row.name}>
                  <label htmlFor={`${id}-${row.name}`}>{row.label}</label>
                  <NativeSelect
                    id={`${id}-${row.name}`}
                    name={row.name}
                    value={value === null ? 'inherit' : String(value)}
                    onChange={(event) => setChoice(row.name, event.currentTarget.value)}
                  >
                    <option value="inherit">Inherit</option>
                    {Object.entries(row.options).map(([option, label]) => (
                      <option key={option} value={option}>
                        {label}
                      </option>
                    ))}
                  </NativeSelect>
                </div>
              );
            })}
          </fieldset>
          <p>When every choice inherits, saving removes this profile.</p>
          <div className="ra-setup-actions">
            <Button type="submit" disabled={busy} focusableWhenDisabled>
              Save profile
            </Button>
            <Button
              type="button"
              variant="secondary"
              disabled={busy}
              focusableWhenDisabled
              onClick={() => {
                write.reset();
                pendingFocus.current = 'actions';
                setDraft(null);
              }}
            >
              Cancel
            </Button>
          </div>
        </form>
      )}

      <div role="status">
        {busy && <p>Saving notification profile…</p>}
        {draft && filled && !write.isError && (
          <p>Filled the draft from {presetNames[filled]}. Save the profile to keep it.</p>
        )}
        {!busy && write.isError && (
          <p>
            {isChanged(write.error)
              ? draft
                ? 'This profile changed after you opened it, so your draft was not saved. The effective choices above now include that change. To save your changes, select Cancel, select Edit profile, and enter them again.'
                : 'This profile changed after you opened it, so it was not removed. Review the effective choices above, then try again.'
              : errorMessage(write.error)}
          </p>
        )}
        {!busy && write.isSuccess && (
          <p>
            {write.data.profile
              ? 'Notification profile saved.'
              : write.data.removed
                ? 'Profile removed. Every choice now comes from a broader profile.'
                : 'No profile is saved here.'}
          </p>
        )}
      </div>

      {!gameScope && (
        <SavedProfiles
          query={saved}
          disabled={draft !== null || busy}
          onOpen={(next) => {
            showScope(next);
            open(next);
          }}
        />
      )}
    </section>
  );
}

function SavedProfiles({
  query,
  disabled,
  onOpen,
}: {
  query: UseInfiniteQueryResult<InfiniteData<NotificationProfilePage, unknown>>;
  disabled: boolean;
  onOpen: (scope: Scope) => void;
}) {
  const id = useId();
  const profiles = query.data?.pages.flatMap((page) => page.profiles) ?? [];
  return (
    <section aria-labelledby={`${id}-heading`}>
      <h3 id={`${id}-heading`}>Saved profiles</h3>
      {query.isPending && <p role="status">Checking saved profiles…</p>}
      {query.isError && (
        <div role="status">
          <p>Could not list saved profiles. {errorMessage(query.error)}</p>
          <Button
            type="button"
            variant="link"
            disabled={query.isFetching}
            focusableWhenDisabled
            onClick={() => void query.refetch()}
          >
            List saved profiles again
          </Button>
        </div>
      )}
      {query.isSuccess && profiles.length === 0 && <p>No notification profiles are saved.</p>}
      {profiles.length > 0 && (
        <ul className="notification-saved">
          {profiles.map((item) => {
            const scope = { gameId: item.scope.gameId, device: item.scope.device };
            return (
              <li key={`${scope.gameId ?? 0}/${scope.device ?? ''}`}>
                <Button
                  type="button"
                  variant="link"
                  disabled={disabled}
                  focusableWhenDisabled
                  onClick={() => onOpen(scope)}
                >
                  {scopeLabel(scope)}
                </Button>
              </li>
            );
          })}
        </ul>
      )}
      {query.hasNextPage && (
        <Button
          type="button"
          variant="secondary"
          disabled={query.isFetchingNextPage}
          focusableWhenDisabled
          onClick={() => void query.fetchNextPage()}
        >
          Show more profiles
        </Button>
      )}
    </section>
  );
}
