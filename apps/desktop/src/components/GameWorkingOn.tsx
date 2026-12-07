import { useIsMutating, useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { Link } from '@tanstack/react-router';
import { useCallback, useId, useRef, useState } from 'react';

import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';

import { publicId } from '../lib/discover-search';
import { ApplicationError, errorMessage } from '../lib/errors';
import {
  applicationKeys,
  raSelectedProfileQueryOptions,
  raWorkingOnPageQueryOptions,
  type RaProfileClient,
  type RaWorkingOnClient,
  type RaWorkingOnNotesClient,
} from '../lib/library-queries';
import { GameWorkingOnNote } from './GameWorkingOnNote';
import { LibraryPageNavigation } from './LibraryPageNavigation';

type MoveDirection = Parameters<RaWorkingOnClient['move']>[4];

type Props = {
  clientId: string;
  gameId: number;
  setId: number;
  profiles: RaProfileClient;
  service: RaWorkingOnClient;
  notes?: RaWorkingOnNotesClient | null;
};

function isProfileError(error: unknown) {
  return error instanceof ApplicationError && error.code === 'invalid_ra_account_identifier';
}

export function GameWorkingOn({ profiles, ...props }: Props) {
  const heading = useId();
  const headingRef = useRef<HTMLHeadingElement>(null);
  const focusHeading = useCallback(
    (preventScroll = true) => headingRef.current?.focus({ preventScroll }),
    [],
  );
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
          focusHeading={focusHeading}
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
  notes,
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
  const [draft, setDraft] = useState('');
  const [reordering, setReordering] = useState(false);
  const [note, setNote] = useState<{
    achievementId: number;
    index: number;
  } | null>(null);
  const notePanelId = useId();
  const activeNoteTrigger = useRef<HTMLButtonElement>(null);
  const [noteProfileChanged, setNoteProfileChanged] = useState(false);
  const invalidateNoteProfile = useCallback(
    (restoreFocus: boolean) => {
      if (restoreFocus) focusHeading(false);
      setNoteProfileChanged(true);
      setNote(null);
    },
    [focusHeading],
  );
  const addId = useId();
  const addDisclosure = useRef<HTMLDetailsElement | null>(null);
  const setAddDisclosure = useCallback(
    (disclosure: HTMLDetailsElement | null) => {
      if (!disclosure && addDisclosure.current?.contains(document.activeElement)) {
        focusHeading(false);
      }
      addDisclosure.current = disclosure;
    },
    [focusHeading],
  );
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
  const addition = useMutation({
    mutationKey: [...scope, 'add'],
    mutationFn: (achievementId: number) => service.add(gameId, setId, accountUlid, achievementId),
    networkMode: 'always',
    retry: false,
    onSuccess: async (result) => {
      if (result === 'added' || result === 'already_added') {
        await cache.cancelQueries({ queryKey: scope });
        await cache.invalidateQueries({ queryKey: scope });
        if (result === 'added') setDraft('');
      }
    },
  });
  const removal = useMutation({
    mutationKey: [...scope, 'remove'],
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
  async function restartPages() {
    await cache.cancelQueries({ queryKey: scope });
    await cache.invalidateQueries({ queryKey: scope, refetchType: 'none' });
    setPagination({ cursors: [null], index: 0 });
    if (index === 0) await page.refetch();
  }

  const movement = useMutation({
    mutationKey: [...scope, 'move'],
    mutationFn: ({
      achievementId,
      direction,
    }: {
      achievementId: number;
      direction: MoveDirection;
    }) => service.move(gameId, setId, accountUlid, achievementId, direction),
    networkMode: 'always',
    retry: false,
    onSuccess: restartPages,
  });
  const busy = useIsMutating({ mutationKey: scope }) > 0;
  const profileChanged =
    noteProfileChanged ||
    isProfileError(page.error) ||
    isProfileError(removal.error) ||
    isProfileError(addition.error) ||
    isProfileError(movement.error);
  const data = profileChanged ? undefined : page.data;
  const openNote = !profileChanged && notes ? note : null;
  const objectives = data?.entries ?? [];
  const noteOutsidePage =
    openNote && !objectives.some((entry) => entry.achievementId === openNote.achievementId)
      ? openNote
      : null;
  // Keep the same mounted editor if a fresh page no longer contains this objective.
  const rows = [...objectives];
  if (noteOutsidePage) {
    rows.splice(noteOutsidePage.index, 0, {
      achievementId: noteOutsidePage.achievementId,
      publishedInSavedSet: null,
    });
  }
  const next = data?.nextCursor;
  const canNavigate = !page.isFetching && !profileChanged && !busy && !reloading;
  const addAchievement = publicId(draft.trim());

  function mutationBlocked() {
    return reloadInProgress.current || cache.isMutating({ mutationKey: scope }) !== 0;
  }

  function add() {
    if (addAchievement === undefined || mutationBlocked()) return;
    removal.reset();
    movement.reset();
    addition.mutate(addAchievement);
  }

  function remove(achievementId: number, button: HTMLElement) {
    if (mutationBlocked()) return;
    addition.reset();
    movement.reset();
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

  function move(achievementId: number, direction: MoveDirection, button: HTMLElement) {
    if (note || page.isError || page.isFetching || mutationBlocked()) return;
    removal.reset();
    addition.reset();
    const hadFocus = document.activeElement === button;
    const restoreFocus = () => {
      if (
        hadFocus &&
        (document.activeElement === button || document.activeElement === document.body)
      ) {
        focusHeading(false);
      }
    };
    movement.mutate(
      { achievementId, direction },
      {
        onSuccess: restoreFocus,
        onError: (error) => {
          if (isProfileError(error)) restoreFocus();
        },
      },
    );
  }

  async function reload(button: HTMLElement) {
    if (mutationBlocked()) return;
    reloadInProgress.current = true;
    setReloading(true);
    const hadFocus = document.activeElement === button;
    try {
      if ((await refreshProfile()) === accountUlid) {
        removal.reset();
        addition.reset();
        movement.reset();
        setNoteProfileChanged(false);
        if (page.error instanceof ApplicationError && page.error.code === 'invalid_library_page') {
          if (hadFocus && document.activeElement === button) focusHeading();
          await restartPages();
        } else {
          await page.refetch();
        }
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
      {noteProfileChanged && (
        <p role="status">The selected RetroAchievements profile changed. Reload objectives.</p>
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
      {addition.isError && (
        <p role="status">Couldn’t add the objective. {errorMessage(addition.error)}</p>
      )}
      {addition.isSuccess && (
        <p role="status">
          {addition.data === 'added' && `Added achievement ${addition.variables} to Working on.`}
          {addition.data === 'already_added' &&
            `Achievement ${addition.variables} is already in Working on.`}
          {addition.data === 'membership_unavailable' &&
            'The saved published achievements for this set are unavailable.'}
          {addition.data === 'achievement_not_published' &&
            `Achievement ${addition.variables} is absent from the saved published set.`}
        </p>
      )}
      {movement.isError && (
        <p role="status">Couldn’t move the objective. {errorMessage(movement.error)}</p>
      )}
      {movement.isSuccess && (
        <p role="status">
          {movement.data === 'moved' && `Moved achievement ${movement.variables.achievementId}.`}
          {movement.data === 'at_boundary' && 'The objective is already at that end of the list.'}
          {movement.data === 'objective_not_found' && 'The objective is absent from Working on.'}
        </p>
      )}
      {!!data?.entries.length && (
        <Button
          type="button"
          variant="secondary"
          size="sm"
          disabled={note !== null || busy || page.isFetching || reloading || page.isError}
          focusableWhenDisabled
          onClick={() => setReordering(!reordering)}
        >
          {reordering ? 'Done reordering' : 'Reorder objectives'}
        </Button>
      )}
      {rows.length > 0 ? (
        <ol className="ra-working-on-entries">
          {rows.map((entry, entryIndex) => {
            const isOutsidePage = noteOutsidePage?.achievementId === entry.achievementId;
            const isEditing = openNote?.achievementId === entry.achievementId;
            return (
              <li key={entry.achievementId}>
                <div className="ra-working-on-row">
                  <span>Achievement {entry.achievementId}</span>
                  {!isOutsidePage && reordering && (
                    <span className="ra-working-on-moves">
                      <Button
                        type="button"
                        variant="link"
                        size="sm"
                        aria-label={`Move earlier, achievement ${entry.achievementId}`}
                        disabled={!canNavigate || !!page.error || (index === 0 && entryIndex === 0)}
                        focusableWhenDisabled
                        onClick={(event) =>
                          move(entry.achievementId, 'earlier', event.currentTarget)
                        }
                      >
                        Move earlier
                      </Button>
                      <Button
                        type="button"
                        variant="link"
                        size="sm"
                        aria-label={`Move later, achievement ${entry.achievementId}`}
                        disabled={
                          !canNavigate || !!page.error || (!next && entryIndex === rows.length - 1)
                        }
                        focusableWhenDisabled
                        onClick={(event) => move(entry.achievementId, 'later', event.currentTarget)}
                      >
                        Move later
                      </Button>
                    </span>
                  )}
                  {notes && !isOutsidePage && !reordering && (
                    <Button
                      type="button"
                      variant="link"
                      size="sm"
                      aria-label={`Edit note for achievement ${entry.achievementId}`}
                      ref={isEditing ? activeNoteTrigger : undefined}
                      aria-expanded={isEditing}
                      aria-controls={isEditing ? notePanelId : undefined}
                      disabled={note !== null || busy || page.isFetching || reloading}
                      focusableWhenDisabled
                      onClick={() =>
                        setNote({ achievementId: entry.achievementId, index: entryIndex })
                      }
                    >
                      Edit note
                    </Button>
                  )}
                  {!isOutsidePage && !reordering && (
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
                  )}
                </div>
                {isOutsidePage ? (
                  <p>This objective is no longer on the current page.</p>
                ) : (
                  <>
                    {entry.publishedInSavedSet === false && (
                      <p>Absent from the saved published set.</p>
                    )}
                    {entry.publishedInSavedSet === null && <p>Saved set membership unavailable.</p>}
                  </>
                )}
                {notes && openNote && isEditing && (
                  <GameWorkingOnNote
                    clientId={clientId}
                    gameId={gameId}
                    setId={setId}
                    accountUlid={accountUlid}
                    id={notePanelId}
                    achievementId={openNote.achievementId}
                    service={notes}
                    onProfileChanged={invalidateNoteProfile}
                    onScopeClosed={focusHeading}
                    onClose={() => {
                      if (activeNoteTrigger.current?.isConnected) activeNoteTrigger.current.focus();
                      else focusHeading(false);
                      setNote(null);
                    }}
                  />
                )}
              </li>
            );
          })}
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
      {!profileChanged && (
        <details ref={setAddDisclosure} className="ra-working-on-add">
          <summary>Add by achievement ID</summary>
          <form
            onSubmit={(event) => {
              event.preventDefault();
              add();
            }}
          >
            <label htmlFor={addId}>Achievement ID</label>
            <div className="ra-working-on-add-fields">
              <Input
                id={addId}
                inputMode="numeric"
                value={draft}
                readOnly={busy || reloading}
                onChange={(event) => {
                  if (mutationBlocked()) return;
                  setDraft(event.currentTarget.value);
                  addition.reset();
                }}
              />
              <Button
                type="submit"
                variant="secondary"
                size="sm"
                disabled={!canNavigate || addAchievement === undefined}
                focusableWhenDisabled
              >
                {addition.isPending ? 'Adding…' : 'Add to Working on'}
              </Button>
            </div>
            {draft && addAchievement === undefined && <p>Enter a valid achievement ID.</p>}
          </form>
        </details>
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
