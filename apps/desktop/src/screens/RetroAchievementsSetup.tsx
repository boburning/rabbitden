import { useIsMutating, useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useRouterState } from '@tanstack/react-router';
import { useEffect, useId, useRef } from 'react';

import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { NativeSelect } from '@/components/ui/native-select';

import type { ApplicationClient } from '../lib/application-client';
import { useApplication } from '../lib/application-context';
import { ApplicationError, errorMessage } from '../lib/errors';
import { capabilitiesQueryOptions } from '../lib/library-queries';
import { RetroAchievementsProfile } from './RetroAchievementsProfile';

type Credentials = NonNullable<ApplicationClient['retroAchievementsCredentials']>;
type LaunchModePreference = NonNullable<ApplicationClient['launchModePreference']>;

function isInvalidKey(error: unknown) {
  return error instanceof ApplicationError && error.code === 'invalid_credential_input';
}

export function RetroAchievementsSetup() {
  const { client } = useApplication();
  const capabilities = useQuery(capabilitiesQueryOptions(client));
  const focusKey = useRouterState({
    select: ({ resolvedLocation }) => resolvedLocation?.hash === 'web-api-key',
  });
  const preference = capabilities.data?.localInventory && client.launchModePreference;

  return (
    <div className="ra-setup-workspace">
      <header className="page-heading">
        <div>
          <h1 tabIndex={-1}>RetroAchievements</h1>
          <p>
            {preference
              ? 'Choose a launch preference and set up progress refresh.'
              : 'Set up progress refresh on this device.'}
          </p>
        </div>
      </header>
      <div className="ra-setup-sections">
        {preference && <DefaultLaunchMode clientId={client.id} service={preference} />}
        {!client.retroAchievementsCredentials ||
        capabilities.data?.raWebApiCredentials === false ? (
          <p>Manage RetroAchievements progress settings in the desktop app.</p>
        ) : capabilities.data ? (
          <>
            {client.retroAchievementsProfiles && (
              <RetroAchievementsProfile
                clientId={client.id}
                service={client.retroAchievementsProfiles}
              />
            )}
            <WebApiKeyForm
              clientId={client.id}
              service={client.retroAchievementsCredentials}
              focusHeading={focusKey}
            />
          </>
        ) : capabilities.error ? (
          <p role="status">{errorMessage(capabilities.error)}</p>
        ) : (
          <p role="status">Checking credential storage support…</p>
        )}
      </div>
    </div>
  );
}

function DefaultLaunchMode({
  clientId,
  service,
}: {
  clientId: string;
  service: LaunchModePreference;
}) {
  const id = useId();
  const queryClient = useQueryClient();
  const preferenceKey = ['default-launch-mode', clientId] as const;
  const mutationKey = ['save-default-launch-mode', clientId] as const;
  const saved = useQuery({
    queryKey: preferenceKey,
    queryFn: service.read,
    networkMode: 'always',
    retry: false,
  });
  const busy = useIsMutating({ mutationKey, exact: true }) > 0;
  const write = useMutation({
    mutationKey,
    mutationFn: (mode: Parameters<LaunchModePreference['save']>[0]) => service.save(mode),
    networkMode: 'always',
    retry: false,
    onSuccess: async (_result, mode) => {
      await queryClient.cancelQueries({ queryKey: preferenceKey, exact: true });
      queryClient.setQueryData(preferenceKey, mode);
    },
  });

  return (
    <section className="ra-setup-form" aria-labelledby={`${id}-heading`}>
      <h2 id={`${id}-heading`}>Preferred launch mode</h2>
      <div className="ra-setup-field">
        <label htmlFor={id}>Default launch mode</label>
        <NativeSelect
          id={id}
          aria-describedby={`${id}-help`}
          aria-disabled={busy || undefined}
          disabled={saved.isPending || saved.isError}
          value={saved.data === undefined ? 'unavailable' : (saved.data ?? 'unset')}
          onChange={(event) => {
            if (queryClient.isMutating({ mutationKey, exact: true })) return;
            const mode = event.currentTarget.value;
            if (mode === 'casual' || mode === 'hardcore' || mode === 'unset') {
              write.mutate(mode === 'unset' ? null : mode);
            }
          }}
        >
          {saved.data === undefined && (
            <option value="unavailable" disabled>
              {saved.isError ? 'Unavailable' : 'Loading…'}
            </option>
          )}
          <option value="unset">No preference</option>
          <option value="casual">Casual</option>
          <option value="hardcore">Hardcore</option>
        </NativeSelect>
        <p id={`${id}-help`}>
          Hardcore is recommended for supported online play. Temporary RetroArch play runs with
          tracking off.
        </p>
      </div>
      <div role="status">
        {saved.isPending && <p>Checking the saved launch mode…</p>}
        {saved.isError && <p>Could not read the saved launch mode. {errorMessage(saved.error)}</p>}
        {busy && <p>Saving launch mode…</p>}
        {!busy && !saved.isError && write.isError && <p>{errorMessage(write.error)}</p>}
        {!busy && !saved.isError && write.isSuccess && (
          <p>
            {write.variables === null
              ? 'Default launch mode cleared.'
              : 'Default launch mode saved.'}
          </p>
        )}
      </div>
      {saved.isError && (
        <Button
          type="button"
          variant="link"
          disabled={busy || saved.isFetching}
          focusableWhenDisabled
          onClick={() => void saved.refetch()}
        >
          Check launch mode again
        </Button>
      )}
    </section>
  );
}

function WebApiKeyForm({
  clientId,
  service,
  focusHeading,
}: {
  clientId: string;
  service: Credentials;
  focusHeading: boolean;
}) {
  const id = useId();
  const heading = useRef<HTMLHeadingElement>(null);
  const keyInput = useRef<HTMLInputElement>(null);
  const saveButton = useRef<HTMLButtonElement>(null);
  const queryClient = useQueryClient();
  const statusKey = ['ra-web-api-key-status', clientId] as const;
  const mutationKey = ['update-ra-web-api-key', clientId] as const;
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
    mutationFn: (action: 'store' | 'remove') => {
      if (action === 'remove') return service.remove();
      const field = keyInput.current;
      const key = field?.value ?? '';
      if (field) field.value = '';
      // The key stays out of mutation variables, which Query retains after settlement.
      return service.store(key);
    },
    onSuccess: async (status) => {
      await queryClient.cancelQueries({ queryKey: statusKey, exact: true });
      queryClient.setQueryData(statusKey, status);
    },
    onError: (error) => {
      if (isInvalidKey(error) && document.activeElement === saveButton.current) {
        keyInput.current?.focus();
      }
    },
    retry: false,
  });
  const invalid = isInvalidKey(write.error);
  const status = saved.isError ? undefined : saved.data;

  useEffect(() => {
    if (focusHeading) heading.current?.focus();
  }, [focusHeading]);

  return (
    <form
      className="ra-setup-form"
      aria-labelledby="web-api-key"
      method="post"
      onSubmit={(event) => {
        event.preventDefault();
        if (!queryClient.isMutating({ mutationKey, exact: true })) write.mutate('store');
      }}
    >
      <h2 id="web-api-key" tabIndex={-1} ref={heading}>
        Web API key
      </h2>
      <p>
        The app keeps this key in your system’s credential store. RetroAchievements checks it when
        you refresh progress.
      </p>
      <p role="status">
        {saved.isError
          ? 'Could not check whether a key is stored.'
          : status === 'stored'
            ? 'A key is stored on this device.'
            : status === 'absent'
              ? 'No key is stored on this device.'
              : 'Checking key status…'}
      </p>
      {saved.isError && (
        <Button
          type="button"
          variant="link"
          disabled={busy || saved.isFetching}
          focusableWhenDisabled
          onClick={() => void saved.refetch()}
        >
          Check key status again
        </Button>
      )}
      <div className="ra-setup-field">
        <label htmlFor={`${id}-key`}>
          {status === 'stored' ? 'New Web API key' : 'Web API key'}
        </label>
        <Input
          id={`${id}-key`}
          name="web-api-key"
          ref={keyInput}
          type="password"
          autoComplete="off"
          required
          readOnly={busy}
          aria-invalid={invalid}
          aria-describedby={invalid ? `${id}-help ${id}-message` : `${id}-help`}
          onInput={() => {
            if (invalid) write.reset();
          }}
        />
        <p id={`${id}-help`}>
          Copy the Web API key from Keys in your RetroAchievements account settings.
        </p>
      </div>
      <div className="ra-setup-actions">
        <Button ref={saveButton} type="submit" disabled={busy} focusableWhenDisabled>
          Save key
        </Button>
        <Button
          type="button"
          variant="secondary"
          disabled={busy || status !== 'stored'}
          focusableWhenDisabled
          onClick={() => {
            if (!queryClient.isMutating({ mutationKey, exact: true })) write.mutate('remove');
          }}
        >
          Remove stored key
        </Button>
      </div>
      <div id={`${id}-message`} role="status">
        {busy && <p>Updating key storage…</p>}
        {!busy && write.isError && <p>{errorMessage(write.error)}</p>}
        {!busy && write.isSuccess && (
          <p>{write.data === 'stored' ? 'Web API key saved.' : 'Web API key removed.'}</p>
        )}
      </div>
    </form>
  );
}
