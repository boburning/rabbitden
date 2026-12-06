import { useQuery } from '@tanstack/react-query';
import { Link } from '@tanstack/react-router';
import { useId, useRef, useState } from 'react';

import { Button } from '@/components/ui/button';

import { ApplicationError, errorMessage } from '../lib/errors';
import {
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

export function GameWorkingOn({ profiles, ...props }: Props) {
  const heading = useId();
  const headingRef = useRef<HTMLHeadingElement>(null);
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
          focusHeading={() => headingRef.current?.focus({ preventScroll: true })}
          refreshProfile={async () => {
            const refreshed = await profile.refetch();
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
  focusHeading: () => void;
  refreshProfile: () => Promise<string | undefined>;
}) {
  const [pagination, setPagination] = useState<{
    cursors: readonly (string | null)[];
    index: number;
  }>({
    cursors: [null],
    index: 0,
  });
  const { index, cursors } = pagination;
  const cursor = cursors[index] ?? null;
  const page = useQuery(
    raWorkingOnPageQueryOptions(clientId, service, gameId, setId, accountUlid, cursor),
  );
  const profileChanged =
    page.error instanceof ApplicationError && page.error.code === 'invalid_ra_account_identifier';
  const data = profileChanged ? undefined : page.data;
  const next = data?.nextCursor;
  const canNavigate = !page.isFetching && !profileChanged;

  async function reload(button: HTMLElement) {
    const hadFocus = document.activeElement === button;
    if ((await refreshProfile()) === accountUlid) {
      await page.refetch();
    } else if (
      hadFocus &&
      (document.activeElement === button || document.activeElement === document.body)
    ) {
      focusHeading();
    }
  }

  return (
    <>
      <p>
        {displayName} · Set {setId}
      </p>
      {page.isFetching && (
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
      {data?.entries.length ? (
        <ol className="ra-working-on-entries">
          {data.entries.map((entry) => (
            <li key={entry.achievementId}>
              Achievement {entry.achievementId}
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
        disabled={page.isFetching}
        focusableWhenDisabled
        onClick={(event) => void reload(event.currentTarget)}
      >
        {page.isError ? 'Retry objectives' : 'Reload objectives'}
      </Button>
    </>
  );
}
