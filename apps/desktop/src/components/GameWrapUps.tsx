import {
  skipToken,
  useIsMutating,
  useMutation,
  useQuery,
  useQueryClient,
} from '@tanstack/react-query';
import { Link, useRouterState } from '@tanstack/react-router';
import { useEffect, useId, useLayoutEffect, useRef, useState, type ReactNode } from 'react';

import { Button } from '@/components/ui/button';

import { ApplicationError, errorMessage } from '../lib/errors';
import { formatDate } from '../lib/format';
import {
  applicationKeys,
  type GameWrapUpsClient,
  raProfileSelectionOptions,
  raSelectedProfileQueryOptions,
  type RaProfileClient,
} from '../lib/library-queries';
import { LibraryPageNavigation } from './LibraryPageNavigation';

type Props = {
  clientId: string;
  gameId: number;
  profiles: RaProfileClient;
  service: GameWrapUpsClient;
};

function profileChanged(error: unknown) {
  return error instanceof ApplicationError && error.code === 'invalid_ra_account_identifier';
}

type Draft = { entryId: string; leftOff: string; nextStep: string };

export const gameWrapUpsSection = 'game-wrap-ups';

export function GameWrapUps({
  clientId,
  gameId,
  profiles,
  service,
  sectionLink,
}: Props & { sectionLink?: ReactNode }) {
  const wrapUpsRequested = useRouterState({
    select: ({ resolvedLocation }) => resolvedLocation?.hash === gameWrapUpsSection,
  });
  const section = useRef<HTMLElement>(null);
  const headingElement = useRef<HTMLHeadingElement>(null);
  const focusAfterCheck = useRef(false);
  const [visible, setVisible] = useState(() => document.hasFocus());
  const profileVerifiedHere = useRef(false);
  const [drafts, setDrafts] = useState<Record<string, Draft | null>>({});
  const [rejectedOwner, setRejectedOwner] = useState<{
    accountUlid: string;
    displayName: string;
  } | null>(null);
  const cache = useQueryClient();
  const options = raSelectedProfileQueryOptions(clientId, profiles);
  const profile = useQuery({ ...options, refetchOnMount: 'always' });
  const { refetch } = profile;
  useEffect(() => {
    if (wrapUpsRequested) headingElement.current?.focus();
  }, [gameId, wrapUpsRequested]);
  useEffect(() => {
    let generation = 0;
    const hide = () => {
      generation++;
      profileVerifiedHere.current = false;
      focusAfterCheck.current = section.current?.contains(document.activeElement) ?? false;
      setRejectedOwner(null);
      setVisible(false);
    };
    const check = () => {
      const request = ++generation;
      profileVerifiedHere.current = false;
      setVisible(false);
      void cache
        .cancelQueries({ queryKey: applicationKeys.raSelectedProfile(clientId), exact: true })
        .then(async () => {
          if (request !== generation) return;
          await refetch();
          if (request === generation) setVisible(true);
        });
    };
    window.addEventListener('blur', hide);
    window.addEventListener('focus', check);
    return () => {
      generation++;
      window.removeEventListener('blur', hide);
      window.removeEventListener('focus', check);
    };
  }, [cache, clientId, refetch]);

  const checking = profile.isPending || (profile.isFetching && !profile.isFetchedAfterMount);
  useLayoutEffect(() => {
    profileVerifiedHere.current = visible && !checking && profile.isSuccess;
    if (!visible || checking || !focusAfterCheck.current) return;
    focusAfterCheck.current = false;
    if (document.activeElement === document.body) headingElement.current?.focus();
  }, [visible, checking, profile.isSuccess]);

  const selected = profile.isSuccess ? profile.data : undefined;
  const owner = visible && !checking ? (rejectedOwner ?? selected) : undefined;
  return (
    <section
      ref={section}
      className="ra-setup-form ra-game-wrap-ups"
      aria-labelledby={gameWrapUpsSection}
    >
      <h2 id={gameWrapUpsSection} ref={headingElement} tabIndex={-1}>
        Wrap-ups
      </h2>
      {sectionLink}
      {visible && checking && <p role="status">Checking the saved profile…</p>}
      {visible && !checking && !rejectedOwner && profile.isError && (
        <>
          <p role="alert">Couldn’t open the saved profile. {errorMessage(profile.error)}</p>
          <Button
            type="button"
            size="sm"
            variant="secondary"
            onClick={() => void profile.refetch()}
          >
            Retry profile
          </Button>
        </>
      )}
      {owner ? (
        <GameWrapUpHistory
          key={owner.accountUlid}
          clientId={clientId}
          gameId={gameId}
          accountUlid={owner.accountUlid}
          displayName={owner.displayName}
          service={service}
          profiles={profiles}
          draft={drafts[owner.accountUlid] ?? null}
          setDraft={(draft) => {
            setDrafts((previous) => ({ ...previous, [owner.accountUlid]: draft }));
          }}
          recovering={rejectedOwner !== null}
          rejectOwner={() => {
            const { accountUlid, displayName } = owner;
            if (
              profileVerifiedHere.current &&
              cache.getQueryData(options.queryKey)?.accountUlid === accountUlid
            ) {
              setRejectedOwner({ accountUlid, displayName });
            }
          }}
          restoreOwner={() => setRejectedOwner(null)}
        />
      ) : owner === null ? (
        <Link to="/retroachievements" className="text-button">
          Choose a saved profile for wrap-ups
        </Link>
      ) : null}
    </section>
  );
}

function GameWrapUpHistory({
  clientId,
  gameId,
  accountUlid,
  displayName,
  service,
  profiles,
  draft,
  setDraft,
  recovering,
  rejectOwner,
  restoreOwner,
}: Props & {
  accountUlid: string;
  displayName: string;
  draft: Draft | null;
  setDraft: (draft: Draft | null) => void;
  recovering: boolean;
  rejectOwner: () => void;
  restoreOwner: () => void;
}) {
  const [historyOpen, setHistoryOpen] = useState(false);
  const [pages, setPages] = useState<readonly (string | null)[]>([null]);
  const [index, setIndex] = useState(0);
  const [selectedEntry, setSelectedEntry] = useState<string | null>(null);
  const [recovery, setRecovery] = useState(0);
  const cache = useQueryClient();
  const scope = ['game-wrap-ups', clientId, gameId, accountUlid] as const;
  const historyScope = [...scope, 'history', recovery];
  const mutationKey = [...scope, 'save'];
  const saving = useIsMutating({ mutationKey, exact: true }) > 0;
  const leftOffInput = useRef<HTMLTextAreaElement>(null);
  const startWrite = useRef<HTMLButtonElement>(null);
  const restoreProfile = useRef<HTMLButtonElement>(null);
  const focusWrite = useRef(false);
  const fieldsId = useId();
  const after = pages[index] ?? null;
  async function forSelectedProfile<Result>(
    operation: () => Promise<Result>,
    signal?: AbortSignal,
  ): Promise<Result> {
    try {
      return await operation();
    } catch (error) {
      if (profileChanged(error) && !signal?.aborted) rejectOwner();
      throw error;
    }
  }

  const summary = useQuery({
    queryKey: [...historyScope, 'page', after],
    queryFn: ({ signal }) =>
      forSelectedProfile(() => service.page(gameId, accountUlid, after), signal),
    enabled: historyOpen && !recovering,
    networkMode: 'always',
    retry: false,
    gcTime: 0,
  });
  const entry = useQuery({
    queryKey: [...historyScope, 'entry', selectedEntry],
    queryFn:
      selectedEntry === null
        ? skipToken
        : ({ signal }) =>
            forSelectedProfile(() => service.read(gameId, accountUlid, selectedEntry), signal),
    enabled: historyOpen && selectedEntry !== null && !recovering,
    networkMode: 'always',
    retry: false,
    gcTime: 0,
  });
  const save = useMutation({
    mutationKey,
    mutationFn: (submitted: Draft) =>
      forSelectedProfile(() =>
        service.save(gameId, accountUlid, submitted.entryId, submitted.leftOff, submitted.nextStep),
      ),
    networkMode: 'always',
    retry: false,
    gcTime: 0,
    onSuccess: async () => {
      setDraft(null);
      setSelectedEntry(null);
      setPages([null]);
      setIndex(0);
      await cache.invalidateQueries({ queryKey: [...historyScope, 'page'] });
    },
  });

  const staleProfile =
    recovering ||
    profileChanged(save.error) ||
    profileChanged(summary.error) ||
    profileChanged(entry.error);
  const selectionOptions = raProfileSelectionOptions(clientId, profiles, cache);
  const selecting = useIsMutating({ mutationKey: selectionOptions.mutationKey, exact: true }) > 0;
  const restore = useMutation(selectionOptions);

  useLayoutEffect(() => {
    if (staleProfile) {
      if (document.activeElement === document.body) restoreProfile.current?.focus();
      return;
    }
    if (draft && leftOffInput.current && focusWrite.current) {
      focusWrite.current = false;
      leftOffInput.current.focus();
    }
    if (!draft && startWrite.current && focusWrite.current) {
      focusWrite.current = false;
      startWrite.current.focus();
    }
  }, [draft, staleProfile]);
  const currentPage = summary.isSuccess && !summary.isFetching ? summary.data : null;
  const currentEntry = entry.isSuccess && !entry.isFetching ? entry.data : null;
  const older = currentPage?.nextAfterEntryId;

  function openDraft() {
    focusWrite.current = true;
    save.reset();
    setDraft({ entryId: crypto.randomUUID().replaceAll('-', ''), leftOff: '', nextStep: '' });
  }

  function browse(pageIndex: number, cursors: readonly (string | null)[]) {
    setSelectedEntry(null);
    setPages(cursors);
    setIndex(pageIndex);
  }

  if (staleProfile) {
    return (
      <>
        <p role="alert">
          The selected RetroAchievements profile changed.
          {draft && ' Your draft is ready to resume when you switch back.'}
        </p>
        <Button
          ref={restoreProfile}
          type="button"
          size="sm"
          variant="secondary"
          disabled={saving || selecting}
          focusableWhenDisabled
          onClick={() => {
            if (
              saving ||
              cache.isMutating({ mutationKey: selectionOptions.mutationKey, exact: true })
            )
              return;
            void cache.cancelQueries({ queryKey: historyScope });
            restore.mutate(accountUlid, {
              onSuccess: (profile) => {
                if (profile?.accountUlid !== accountUlid) return;
                focusWrite.current = document.activeElement === restoreProfile.current;
                setHistoryOpen(false);
                setSelectedEntry(null);
                setPages([null]);
                setIndex(0);
                setRecovery((revision) => revision + 1);
                save.reset();
                restoreOwner();
              },
            });
          }}
        >
          {selecting ? 'Switching profiles…' : `Switch back to ${displayName}`}
        </Button>
        {restore.isError && (
          <p role="alert">Couldn’t switch profiles. {errorMessage(restore.error)}</p>
        )}
      </>
    );
  }

  return (
    <>
      <p>{displayName}</p>
      {draft ? (
        <form
          className="ra-setup-form"
          onSubmit={(event) => {
            event.preventDefault();
            if (cache.isMutating({ mutationKey, exact: true })) return;
            if (!draft.leftOff.trim() && !draft.nextStep.trim()) return;
            focusWrite.current = event.currentTarget.contains(document.activeElement);
            save.mutate(draft, {
              onError: () => {
                focusWrite.current = false;
              },
            });
          }}
        >
          <label htmlFor={`${fieldsId}-left`}>Where I left off</label>
          <textarea
            id={`${fieldsId}-left`}
            className="ui-input"
            rows={3}
            ref={leftOffInput}
            value={draft.leftOff}
            readOnly={saving}
            onChange={(event) => setDraft({ ...draft, leftOff: event.currentTarget.value })}
          />
          <label htmlFor={`${fieldsId}-next`}>My next step</label>
          <textarea
            id={`${fieldsId}-next`}
            className="ui-input"
            rows={3}
            value={draft.nextStep}
            readOnly={saving}
            onChange={(event) => setDraft({ ...draft, nextStep: event.currentTarget.value })}
          />
          <div className="ra-game-wrap-up-actions">
            <Button
              type="submit"
              size="sm"
              disabled={saving || (!draft.leftOff.trim() && !draft.nextStep.trim())}
              focusableWhenDisabled
            >
              {saving ? 'Saving wrap-up…' : 'Save wrap-up'}
            </Button>
            <Button
              type="button"
              size="sm"
              variant="secondary"
              disabled={saving}
              focusableWhenDisabled
              onClick={() => {
                if (cache.isMutating({ mutationKey, exact: true })) return;
                focusWrite.current = true;
                save.reset();
                setDraft(null);
              }}
            >
              Discard draft
            </Button>
          </div>
        </form>
      ) : (
        <Button ref={startWrite} type="button" size="sm" variant="secondary" onClick={openDraft}>
          Write a wrap-up
        </Button>
      )}
      {save.isError && <p role="alert">Couldn’t save the wrap-up. {errorMessage(save.error)}</p>}
      {save.isSuccess && <p role="status">Wrap-up saved.</p>}

      <details
        open={historyOpen}
        onToggle={(event) => {
          const open = event.currentTarget.open;
          setHistoryOpen(open);
          if (!open) setSelectedEntry(null);
        }}
      >
        <summary>Earlier wrap-ups</summary>
        {historyOpen && (
          <>
            {summary.isFetching && <p role="status">Reading earlier wrap-ups…</p>}
            {summary.isError && (
              <>
                <p role="alert">{errorMessage(summary.error)}</p>
                <Button size="sm" variant="secondary" onClick={() => void summary.refetch()}>
                  Retry earlier wrap-ups
                </Button>
              </>
            )}
            {currentPage &&
              (currentPage.entries.length === 0 ? (
                <p>No saved wrap-ups on this page.</p>
              ) : (
                <ul>
                  {currentPage.entries.map((item) => (
                    <li key={item.entryId}>
                      <Button
                        type="button"
                        size="sm"
                        variant="link"
                        aria-pressed={selectedEntry === item.entryId}
                        onClick={() =>
                          setSelectedEntry(selectedEntry === item.entryId ? null : item.entryId)
                        }
                      >
                        Read wrap-up · {formatDate(item.savedAt, 'medium')}
                      </Button>
                    </li>
                  ))}
                </ul>
              ))}
            {(index > 0 || older) && (
              <LibraryPageNavigation
                label="Wrap-up pages"
                first={index > 0 ? () => browse(0, pages) : undefined}
                prev={index > 0 ? () => browse(index - 1, pages) : undefined}
                next={
                  older ? () => browse(index + 1, [...pages.slice(0, index + 1), older]) : undefined
                }
              />
            )}
            {selectedEntry && (
              <>
                {entry.isFetching && <p role="status">Reading saved wrap-up…</p>}
                {entry.isError && (
                  <>
                    <p role="alert">{errorMessage(entry.error)}</p>
                    <Button size="sm" variant="secondary" onClick={() => void entry.refetch()}>
                      Retry saved wrap-up
                    </Button>
                  </>
                )}
                {entry.isSuccess && entry.data === null && (
                  <p>This saved wrap-up is unavailable.</p>
                )}
                {currentEntry && (
                  <dl className="ra-game-wrap-up-text">
                    {currentEntry.leftOff && (
                      <>
                        <dt>Where I left off</dt>
                        <dd>{currentEntry.leftOff}</dd>
                      </>
                    )}
                    {currentEntry.nextStep && (
                      <>
                        <dt>My next step</dt>
                        <dd>{currentEntry.nextStep}</dd>
                      </>
                    )}
                  </dl>
                )}
              </>
            )}
          </>
        )}
      </details>
    </>
  );
}
