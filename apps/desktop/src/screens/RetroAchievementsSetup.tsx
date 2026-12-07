import { useIsMutating, useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useRouterState } from '@tanstack/react-router';
import { useEffect, useId, useRef } from 'react';

import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';

import { LaunchModeSetting } from '../components/LaunchModeSetting';
import { NotificationProfiles } from '../components/NotificationProfiles';
import { useApplication } from '../lib/application-context';
import { ApplicationError, errorMessage } from '../lib/errors';
import {
  capabilitiesQueryOptions,
  raWebApiKeyStatusQueryOptions,
  type RaCredentialsClient,
} from '../lib/library-queries';
import { RetroAchievementsChecklistPreview } from './RetroAchievementsChecklistPreview';
import { RetroAchievementsProfile } from './RetroAchievementsProfile';
import { TrackedRetroArchSignIn } from './TrackedRetroArchSignIn';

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
  const notifications = capabilities.data?.localInventory && client.notificationProfiles;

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
        {preference && <LaunchModeSetting clientId={client.id} service={preference} />}
        {notifications && <NotificationProfiles clientId={client.id} service={notifications} />}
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
            {client.retroAchievementsProfiles && client.trackedRetroArchSignIn && (
              <TrackedRetroArchSignIn
                clientId={client.id}
                credentials={client.retroAchievementsCredentials}
                profiles={client.retroAchievementsProfiles}
                service={client.trackedRetroArchSignIn}
              />
            )}
          </>
        ) : capabilities.error ? (
          <p role="status">{errorMessage(capabilities.error)}</p>
        ) : (
          <p role="status">Checking credential storage support…</p>
        )}
        {capabilities.data?.localInventory && client.previewRaChecklistLink && (
          <RetroAchievementsChecklistPreview
            preview={client.previewRaChecklistLink}
            checkRoutes={client.checkRaChecklistSavedRoutes}
            adopt={client.adoptRaGameChecklist}
            clientId={client.id}
          />
        )}
      </div>
    </div>
  );
}

function WebApiKeyForm({
  clientId,
  service,
  focusHeading,
}: {
  clientId: string;
  service: RaCredentialsClient;
  focusHeading: boolean;
}) {
  const id = useId();
  const heading = useRef<HTMLHeadingElement>(null);
  const keyInput = useRef<HTMLInputElement>(null);
  const saveButton = useRef<HTMLButtonElement>(null);
  const queryClient = useQueryClient();
  const statusOptions = raWebApiKeyStatusQueryOptions(clientId, service);
  const statusKey = statusOptions.queryKey;
  const mutationKey = ['update-ra-web-api-key', clientId] as const;
  const saved = useQuery(statusOptions);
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
