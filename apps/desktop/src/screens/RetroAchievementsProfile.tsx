import type { RaAccountProfile } from '@rabbitden/contracts/native';
import { useIsMutating, useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useId, useRef } from 'react';

import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';

import type { ApplicationClient } from '../lib/application-client';
import { ApplicationError, errorMessage } from '../lib/errors';
import { formatDate } from '../lib/format';
import { applicationKeys } from '../lib/library-queries';

type Profiles = NonNullable<ApplicationClient['retroAchievementsProfiles']>;

export function RetroAchievementsProfile({
  clientId,
  service,
}: {
  clientId: string;
  service: Profiles;
}) {
  const id = useId();
  const heading = useRef<HTMLHeadingElement>(null);
  const cache = useQueryClient();
  const selectedKey = [...applicationKeys.raChecks(clientId), 'selected-profile'] as const;
  const selectionKey = [...selectedKey, 'select'] as const;
  const selected = useQuery({
    queryKey: selectedKey,
    queryFn: service.selected,
    networkMode: 'always',
    retry: false,
  });
  const select = useMutation({
    mutationKey: selectionKey,
    mutationFn: (accountUlid: string | null) => service.select(accountUlid),
    networkMode: 'always',
    retry: false,
    onSuccess: async (profile) => {
      await cache.cancelQueries({ queryKey: selectedKey, exact: true });
      cache.setQueryData(selectedKey, profile);
      await cache.resetQueries({ queryKey: applicationKeys.raSelectedProgress(clientId) });
    },
  });
  const find = useMutation({
    mutationFn: (identifier: string) => service.find(identifier),
    networkMode: 'always',
    retry: false,
    onSuccess: () => cache.invalidateQueries({ queryKey: selectedKey, exact: true }),
  });
  const selecting = useIsMutating({ mutationKey: selectionKey, exact: true }) > 0;
  const busy = find.isPending || selecting;
  const candidate = find.data;
  const sameProfile = candidate?.accountUlid === selected.data?.accountUlid;
  const missingKey =
    find.error instanceof ApplicationError && find.error.code === 'ra_web_api_key_missing';

  function choose(accountUlid: string | null) {
    if (!busy && !cache.isMutating({ mutationKey: selectionKey, exact: true })) {
      select.mutate(accountUlid);
    }
  }

  return (
    <form
      className="ra-setup-form"
      aria-labelledby={`${id}-heading`}
      onSubmit={(event) => {
        event.preventDefault();
        if (busy) return;
        const identifier = new FormData(event.currentTarget).get('profile');
        if (typeof identifier === 'string') {
          select.reset();
          find.mutate(identifier);
        }
      }}
    >
      <h2 id={`${id}-heading`} tabIndex={-1} ref={heading}>
        Library progress profile
      </h2>
      {selected.data && <ProfileCard profile={selected.data} />}
      {selected.isError ? (
        <div role="status">
          <p>
            {selected.data
              ? 'Could not reload the selected profile. Showing the last saved result. '
              : 'Could not read the selected profile. '}
            {errorMessage(selected.error)}
          </p>
          <Button
            type="button"
            variant="link"
            onClick={() => {
              heading.current?.focus();
              void selected.refetch();
            }}
          >
            Reload profile
          </Button>
        </div>
      ) : !selected.data ? (
        <p>{selected.isPending ? 'Opening the saved profile…' : 'No profile is selected.'}</p>
      ) : null}

      <div className="ra-setup-field">
        <label htmlFor={`${id}-profile`}>RetroAchievements username or account ULID</label>
        <Input
          id={`${id}-profile`}
          name="profile"
          required
          readOnly={busy}
          autoComplete="off"
          autoCapitalize="none"
          spellCheck={false}
          onInput={() => {
            if (find.isError || find.isSuccess) find.reset();
          }}
        />
      </div>
      <div className="ra-setup-actions">
        <Button type="submit" disabled={busy} focusableWhenDisabled>
          Find profile
        </Button>
        <Button
          type="button"
          variant="secondary"
          disabled={busy || !selected.data}
          focusableWhenDisabled
          onClick={() => choose(null)}
        >
          Clear selected profile
        </Button>
      </div>
      <div role="status">
        {find.isPending && <p>Looking up the profile…</p>}
        {find.isSuccess && sameProfile && !busy && !select.isSuccess && (
          <p>That profile is already selected.</p>
        )}
        {find.isError && (
          <p>
            {missingKey
              ? 'Save a Web API key below to look up a profile on RetroAchievements.'
              : errorMessage(find.error)}
          </p>
        )}
        {select.isError && <p>{errorMessage(select.error)}</p>}
        {select.isSuccess && (
          <p>
            {select.data
              ? 'Library progress profile selected.'
              : 'Library progress profile cleared.'}
          </p>
        )}
      </div>
      {candidate && (
        <div className="ra-profile-choice">
          {!sameProfile && <ProfileCard profile={candidate} />}
          <Button
            type="button"
            variant="secondary"
            disabled={busy || sameProfile}
            focusableWhenDisabled
            onClick={() => choose(candidate.accountUlid)}
          >
            Use for Library progress
          </Button>
        </div>
      )}
    </form>
  );
}

function ProfileCard({ profile }: { profile: RaAccountProfile }) {
  return (
    <div className="ra-profile-summary">
      <strong>{profile.displayName}</strong>
      <dl className="detail-facts">
        <div>
          <dt>Hardcore points</dt>
          <dd>{profile.hardcorePoints}</dd>
        </div>
        <div>
          <dt>Casual points</dt>
          <dd>{profile.casualPoints}</dd>
        </div>
      </dl>
      <p>Saved {formatDate(profile.fetchedAt, 'medium')}</p>
    </div>
  );
}
