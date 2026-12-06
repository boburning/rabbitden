import { useIsMutating, useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { Link } from '@tanstack/react-router';
import { useId, useRef, useState } from 'react';

import { Button } from '@/components/ui/button';

import { ApplicationError, errorMessage } from '../lib/errors';
import {
  applicationKeys,
  raSelectedProfileQueryOptions,
  raWorkingOnPageQueryOptions,
  type RaProfileClient,
  type RaWorkingOnClient,
} from '../lib/library-queries';
import { LibraryPageNavigation } from './LibraryPageNavigation';

type Props = {
  clientId: string;
  gameId: number;
  setId: number;
  profiles: RaProfileClient;
  service: RaWorkingOnClient;
};

function isProfileError(error: unknown) {
  return error instanceof ApplicationError && error.code === 'invalid_ra_account_identifier';
}

export function GameWorkingOn({ profiles, ...props }: Props) {
  const heading = useId();
  const headingRef = useRef<HTMLHeadingElement>(null);
  const cache = useQueryClient();
  const profile = useQuery(raSelectedProfileQueryOptions(props.clientId, profiles));

  return (
    <section className="ra-setup-form ra-working-on" aria-labelledby={heading}>
      <h2 id={heading} ref={headingRef} tabIndex={-1}>
        Working on
      </h2>
      {profile.isError ? (
        <>
          <p role="status">Couldn’t open the saved profile. {errorMessage(profile.error)}</p>
          <Button
            type="button"
            size="sm"
            variant="secondary"
            onClick={(event) => {
              if (document.activeElement === event.currentTarget) {
                headingRef.current?.focus({ preventScroll: true });
              }
              void profile.refetch();
            }}
          >
            Retry profile
          </Button>
        </>
      ) : profile.data ? (
        <WorkingOnPage
          key={JSON.stringify([props.gameId, props.setId, profile.data.accountUlid])}
          {...props}
          accountUlid={profile.data.accountUlid}
          displayName={profile.data.displayName}
          focusHeading={(preventScroll = true) => headingRef.current?.focus({ preventScroll })}
          refreshProfile={async () => {
            const previous = profile.data?.accountUlid;
            const refreshed = await profile.refetch();
            if (refreshed.isSuccess && refreshed.data?.accountUlid !== previous) {
              await cache.resetQueries({
                queryKey: applicationKeys.raSelectedProgress(props.clientId),
              });
            }
            return refreshed.isSuccess ? refreshed.data?.accountUlid : undefined;
          }}
        />
      ) : profile.isPending ? (
        <p role="status">Opening the saved profile…</p>
      ) : (
        <Link to="/retroachievements" className="text-button">
          Choose a saved profile for Working on
        </Link>
      )}
    </section>
  );
}

function WorkingOnPage({
  clientId,
  gameId,
  setId,
  service,
  accountUlid,
  displayName,
  focusHeading,
  refreshProfile,
}: Omit<Props, 'profiles'> & {
  accountUlid: string;
  displayName: string;
  focusHeading: (preventScroll?: boolean) => void;
  refreshProfile: () => Promise<string | undefined>;
}) {
  const [pagination, setPagination] = useState<{
    cursors: readonly (string | null)[];
    index: number;
  }>({
    cursors: [null],
    index: 0,
  });
  const [reloading, setReloading] = useState(false);
  const reloadInProgress = useRef(false);
  const { index, cursors } = pagination;
  const cursor = cursors[index] ?? null;
  const cache = useQueryClient();
  const pageOptions = raWorkingOnPageQueryOptions(
    clientId,
    service,
    gameId,
    setId,
    accountUlid,
    cursor,
  );
  const page = useQuery(pageOptions);
  const scope = applicationKeys.raWorkingOn(clientId, gameId, setId, accountUlid);
  const mutationKey = [...scope, 'remove'] as const;
  const removal = useMutation({
    mutationKey,
    mutationFn: (achievementId: number) =>
      service.remove(gameId, setId, accountUlid, achievementId),
    networkMode: 'always',
    retry: false,
    onSuccess: async (_, achievementId) => {
      await cache.cancelQueries({ queryKey: scope });
      cache.setQueryData(
        pageOptions.queryKey,
        (current) =>
          current && {
            ...current,
            entries: current.entries.filter((entry) => entry.achievementId !== achievementId),
          },
      );
      await cache.invalidateQueries({ queryKey: scope });
      const updated = cache.getQueryState(pageOptions.queryKey);
      if (index > 0 && updated?.status === 'success' && updated.data?.entries.length === 0) {
        setPagination({ cursors: cursors.slice(0, index), index: index - 1 });
      } else if (updated?.status === 'success' && updated.data && !updated.data.nextCursor) {
        setPagination({ cursors: cursors.slice(0, index + 1), index });
      }
    },
  });
  const busy = useIsMutating({ mutationKey, exact: true }) > 0;
  const profileChanged = isProfileError(page.error) || isProfileError(removal.error);
  const data = profileChanged ? undefined : page.data;
  const next = data?.nextCursor;
  const canNavigate = !page.isFetching && !profileChanged && !busy && !reloading;

  function remove(achievementId: number, button: HTMLElement) {
    if (reloadInProgress.current || cache.isMutating({ mutationKey, exact: true })) return;
    const hadFocus = document.activeElement === button;
    const restoreFocus = () => {
      if (
        hadFocus &&
        (document.activeElement === button || document.activeElement === document.body)
      ) {
        focusHeading(false);
      }
    };
    removal.mutate(achievementId, {
      onSuccess: restoreFocus,
      onError: (error) => {
        if (isProfileError(error)) restoreFocus();
      },
    });
  }

  async function reload(button: HTMLElement) {
    if (reloadInProgress.current || cache.isMutating({ mutationKey, exact: true })) return;
    reloadInProgress.current = true;
    setReloading(true);
    const hadFocus = document.activeElement === button;
    try {
      if ((await refreshProfile()) === accountUlid) {
        removal.reset();
        await page.refetch();
      } else if (
        hadFocus &&
        (document.activeElement === button || document.activeElement === document.body)
      ) {
        focusHeading();
      }
    } finally {
      reloadInProgress.current = false;
      setReloading(false);
    }
  }

  return (
    <>
      <p>
        {displayName} · Set {setId}
      </p>
      {(page.isFetching || reloading) && (
        <p role="status">
          {page.isPending ? 'Opening saved objectives…' : 'Reloading saved objectives…'}
        </p>
      )}
      {page.isError && (
        <p role="status">
          {data
            ? 'Couldn’t reload objectives. Showing the last saved page. '
            : 'Couldn’t open saved objectives. '}
          {errorMessage(page.error)}
        </p>
      )}
      {removal.isError && (
        <p role="status">Couldn’t remove the objective. {errorMessage(removal.error)}</p>
      )}
      {removal.isSuccess && (
        <p role="status">
          {removal.data
            ? `Removed achievement ${removal.variables} from Working on.`
            : `Achievement ${removal.variables} is already absent from Working on.`}
        </p>
      )}
      {data?.entries.length ? (
        <ol className="ra-working-on-entries">
          {data.entries.map((entry) => (
            <li key={entry.achievementId}>
              <div className="ra-working-on-row">
                <span>Achievement {entry.achievementId}</span>
                <Button
                  type="button"
                  variant="link"
                  size="sm"
                  aria-label={`Remove achievement ${entry.achievementId} from Working on`}
                  disabled={busy || page.isFetching || reloading}
                  focusableWhenDisabled
                  onClick={(event) => remove(entry.achievementId, event.currentTarget)}
                >
                  Remove
                </Button>
              </div>
              {entry.publishedInSavedSet === false && <p>Absent from the saved published set.</p>}
              {entry.publishedInSavedSet === null && <p>Saved set membership unavailable.</p>}
            </li>
          ))}
        </ol>
      ) : (
        data && (
          <p>
            {cursor ? 'No saved objectives on this page.' : 'No saved objectives for this set.'}
          </p>
        )
      )}
      {(cursors.length > 1 || next) && (
        <LibraryPageNavigation
          label="Working on pages"
          first={canNavigate && index > 0 ? () => setPagination({ cursors, index: 0 }) : undefined}
          prev={
            canNavigate && index > 0
              ? () => setPagination({ cursors, index: index - 1 })
              : undefined
          }
          next={
            canNavigate && next
              ? () =>
                  setPagination({
                    cursors: [...cursors.slice(0, index + 1), next],
                    index: index + 1,
                  })
              : undefined
          }
        />
      )}
      <Button
        type="button"
        variant="secondary"
        size="sm"
        disabled={page.isFetching || busy || reloading}
        focusableWhenDisabled
        onClick={(event) => void reload(event.currentTarget)}
      >
        {page.isError || profileChanged ? 'Retry objectives' : 'Reload objectives'}
      </Button>
    </>
  );
}
