import { useIsMutating, useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useId, useRef, useState } from 'react';

import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import {
  Sheet,
  SheetClose,
  SheetContent,
  SheetDescription,
  SheetTitle,
  SheetTrigger,
} from '@/components/ui/sheet';

import type { ApplicationClient } from '../lib/application-client';
import { ApplicationError, errorMessage } from '../lib/errors';
import {
  raSelectedProfileQueryOptions,
  raWebApiKeyStatusQueryOptions,
  type RaCredentialsClient,
  type RaProfileClient,
} from '../lib/library-queries';

type SignInClient = NonNullable<ApplicationClient['trackedRetroArchSignIn']>;
type SetupProfile = Pick<
  NonNullable<Awaited<ReturnType<RaProfileClient['selected']>>>,
  'accountUlid' | 'displayName'
>;

function changedSetupPrerequisite(error: unknown) {
  if (!(error instanceof ApplicationError)) return;
  if (error.code === 'ra_login_profile_changed') return 'profile';
  if (error.code === 'ra_web_api_key_missing') return 'key';
}

export function TrackedRetroArchSignIn({
  clientId,
  credentials,
  profiles,
  service,
}: {
  clientId: string;
  credentials: RaCredentialsClient;
  profiles: RaProfileClient;
  service: SignInClient;
}) {
  const id = useId();
  const heading = useRef<HTMLHeadingElement>(null);
  const username = useRef<HTMLInputElement>(null);
  const password = useRef<HTMLInputElement>(null);
  const submit = useRef<HTMLButtonElement>(null);
  const close = useRef<HTMLButtonElement>(null);
  const [target, setTarget] = useState<SetupProfile | null>(null);
  const queryClient = useQueryClient();
  const statusKey = ['tracked-retroarch-sign-in', clientId] as const;
  const mutationKey = [...statusKey, 'write'] as const;
  const profileOptions = raSelectedProfileQueryOptions(clientId, profiles);
  const keyOptions = raWebApiKeyStatusQueryOptions(clientId, credentials);
  const selected = useQuery(profileOptions);
  const key = useQuery(keyOptions);
  const saved = useQuery({
    queryKey: statusKey,
    queryFn: service.status,
    networkMode: 'always',
    retry: false,
  });
  const busy = useIsMutating({ mutationKey, exact: true }) > 0;
  const write = useMutation({
    mutationKey,
    networkMode: 'always',
    retry: false,
    mutationFn: (action: 'setup' | 'remove') => {
      if (action === 'remove') return service.remove();
      const field = password.current;
      if (!target || !username.current || !field) {
        throw new Error('Open tracked sign-in setup again.');
      }
      const singleUsePassword = field.value;
      field.value = '';
      // Query retains the action and the result. Read the password only for this invocation.
      return service.setUp(target.accountUlid, username.current.value, singleUsePassword);
    },
    onSuccess: async (status, action) => {
      await queryClient.cancelQueries({ queryKey: statusKey, exact: true });
      queryClient.setQueryData(statusKey, status);
      if (action === 'setup') {
        setTarget(null);
        await queryClient.invalidateQueries({ queryKey: profileOptions.queryKey, exact: true });
      }
    },
    onError: async (failure, action) => {
      if (action !== 'setup') return;
      const active = document.activeElement;
      const changed = changedSetupPrerequisite(failure);
      if (changed) {
        if (
          active === submit.current ||
          active === username.current ||
          active === password.current
        ) {
          close.current?.focus();
        }
        const queryKey = changed === 'profile' ? profileOptions.queryKey : keyOptions.queryKey;
        await queryClient.invalidateQueries({ queryKey, exact: true });
      } else if (active === submit.current) {
        password.current?.focus();
      }
    },
  });

  const readyProfile =
    !selected.isError && !key.isError && key.data === 'stored' ? selected.data : null;
  const status = saved.isError ? undefined : saved.data;
  const setupFailed = write.variables === 'setup' && write.isError;
  const needsNewSetup = setupFailed && changedSetupPrerequisite(write.error) !== undefined;
  const rejected =
    setupFailed &&
    write.error instanceof ApplicationError &&
    write.error.code === 'ra_login_rejected';

  function setUp(open: boolean) {
    if (open && readyProfile && !busy) {
      write.reset();
      setTarget({ accountUlid: readyProfile.accountUlid, displayName: readyProfile.displayName });
    } else if (!open) {
      if (password.current) password.current.value = '';
      setTarget(null);
    }
  }

  function run(action: 'setup' | 'remove') {
    if (!queryClient.isMutating({ mutationKey, exact: true })) write.mutate(action);
  }

  return (
    <section className="ra-setup-form" aria-labelledby={`${id}-heading`}>
      <h2 id={`${id}-heading`} tabIndex={-1} ref={heading}>
        Tracked RetroArch sign-in
      </h2>
      <p>
        {saved.isError
          ? 'Could not check for a saved sign-in.'
          : status === 'stored'
            ? 'A sign-in is stored on this device.'
            : status === 'absent'
              ? 'No sign-in is stored on this device.'
              : 'Checking sign-in storage…'}
      </p>
      {!readyProfile && (
        <p>
          {selected.isError || key.isError
            ? 'Reload the profile and key status above to set up a sign-in.'
            : selected.isPending || key.isPending
              ? 'Checking the profile and key…'
              : !selected.data
                ? 'Choose a Library progress profile above.'
                : 'Save a Web API key above.'}
        </p>
      )}
      {saved.isError && (
        <Button
          type="button"
          variant="link"
          disabled={saved.isFetching}
          focusableWhenDisabled
          onClick={() => {
            heading.current?.focus();
            void saved.refetch();
          }}
        >
          Check sign-in status again
        </Button>
      )}
      <Sheet open={target !== null} onOpenChange={setUp}>
        <div className="ra-setup-actions">
          <SheetTrigger
            render={
              <Button
                type="button"
                disabled={busy || !readyProfile || !status}
                focusableWhenDisabled
              >
                Set up tracked sign-in
              </Button>
            }
          />
          <Button
            type="button"
            variant="secondary"
            disabled={busy || status !== 'stored'}
            focusableWhenDisabled
            onClick={() => run('remove')}
          >
            Remove stored sign-in
          </Button>
        </div>
        <SheetContent
          className="ra-tracked-sign-in-sheet"
          initialFocus={username}
          showCloseButton={false}
        >
          <div className="ra-setup-form">
            <SheetTitle>Set up tracked sign-in</SheetTitle>
            <SheetDescription>
              Sign in to RetroAchievements for {target?.displayName}. RAbbitDen uses your password
              once and keeps the sign-in token in your system’s credential store.
            </SheetDescription>
            <form
              className="ra-setup-form"
              method="post"
              autoComplete="off"
              onSubmit={(event) => {
                event.preventDefault();
                if (target && !busy && !needsNewSetup) run('setup');
              }}
              onInput={() => {
                if (setupFailed && !needsNewSetup) write.reset();
              }}
            >
              <div className="ra-setup-field">
                <label htmlFor={`${id}-username`}>RetroAchievements username</label>
                <Input
                  id={`${id}-username`}
                  ref={username}
                  autoComplete="off"
                  autoCapitalize="none"
                  spellCheck={false}
                  required
                  readOnly={busy || needsNewSetup}
                  aria-invalid={rejected}
                  aria-describedby={rejected ? `${id}-feedback` : undefined}
                />
              </div>
              <div className="ra-setup-field">
                <label htmlFor={`${id}-password`}>RetroAchievements password</label>
                <Input
                  id={`${id}-password`}
                  ref={password}
                  type="password"
                  autoComplete="off"
                  required
                  readOnly={busy || needsNewSetup}
                  aria-invalid={rejected}
                  aria-describedby={rejected ? `${id}-feedback` : undefined}
                />
              </div>
              <p id={`${id}-feedback`} role="status">
                {busy ? 'Saving sign-in…' : setupFailed ? errorMessage(write.error) : null}
              </p>
              <div className="ra-setup-actions">
                <Button
                  ref={submit}
                  type="submit"
                  disabled={busy || needsNewSetup}
                  focusableWhenDisabled
                >
                  Save sign-in
                </Button>
                <SheetClose
                  render={
                    <Button ref={close} type="button" variant="secondary">
                      {busy || needsNewSetup ? 'Close' : 'Cancel'}
                    </Button>
                  }
                />
              </div>
            </form>
          </div>
        </SheetContent>
      </Sheet>
      <p role="status">
        {target
          ? null
          : busy
            ? 'Updating tracked sign-in…'
            : write.isError
              ? errorMessage(write.error)
              : write.data === 'stored'
                ? 'Tracked sign-in saved.'
                : write.data === 'absent'
                  ? 'Tracked sign-in removed.'
                  : null}
      </p>
    </section>
  );
}
