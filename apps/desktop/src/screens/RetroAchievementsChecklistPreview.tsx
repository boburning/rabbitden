import { useIsMutating, useMutation, useQueryClient } from '@tanstack/react-query';
import { useId, useRef, useState, type ReactNode } from 'react';

import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';

import { LibraryPageNavigation } from '../components/LibraryPageNavigation';
import type { ApplicationClient } from '../lib/application-client';
import { ApplicationError, errorMessage } from '../lib/errors';
import { formatDate } from '../lib/format';
import { RetroAchievementsChecklistAdoption } from './RetroAchievementsChecklistAdoption';

type PreviewLink = NonNullable<ApplicationClient['previewRaChecklistLink']>;
type CheckRoutes = NonNullable<ApplicationClient['checkRaChecklistSavedRoutes']>;
type AdoptChecklist = NonNullable<ApplicationClient['adoptRaGameChecklist']>;
type Preview = Awaited<ReturnType<PreviewLink>>;
type Reference = Preview['groups'][number]['references'][number];
type RouteStatus = Awaited<ReturnType<CheckRoutes>>[number]['status'];
const PAGE_SIZE = 30;

function referenceLabel(reference: Reference) {
  switch (reference.kind) {
    case 'game':
      return `Game ${reference.gameId}`;
    case 'game_set':
      return `Game ${reference.gameId} · Set ${reference.setId}`;
    case 'achievement':
      return `Achievement ${reference.achievementId}`;
  }
}

export function RetroAchievementsChecklistPreview({
  preview,
  checkRoutes,
  adopt,
  clientId,
}: {
  preview: PreviewLink;
  checkRoutes: CheckRoutes | null;
  adopt: AdoptChecklist | null;
  clientId: string;
}) {
  const id = useId();
  const inputId = useId();
  const input = useRef<HTMLInputElement>(null);
  const submittedLink = useRef('');
  const [hasLink, setHasLink] = useState(false);
  const queryClient = useQueryClient();
  const mutationKey = ['preview-ra-checklist-link', inputId] as const;
  const adoptionKey = ['adopt-ra-game-checklist', inputId] as const;
  const adopting = useIsMutating({ mutationKey: adoptionKey, exact: true }) > 0;
  const result = useMutation({
    mutationKey,
    networkMode: 'always',
    retry: false,
    gcTime: 0,
    // A pasted URL may contain private material. Keep it out of cached variables.
    mutationFn: () => {
      submittedLink.current = input.current?.value ?? '';
      return preview(submittedLink.current);
    },
  });
  const invalid =
    result.error instanceof ApplicationError && result.error.code === 'invalid_ra_checklist_link';

  return (
    <section className="ra-setup-form ra-checklist-preview" aria-labelledby={id}>
      <h2 id={id}>Preview a checklist link</h2>
      <form
        onSubmit={(event) => {
          event.preventDefault();
          if (
            input.current?.value.trim() &&
            !queryClient.isMutating({ mutationKey: adoptionKey, exact: true }) &&
            !queryClient.isMutating({ mutationKey, exact: true })
          ) {
            result.mutate();
          }
        }}
      >
        <label htmlFor={inputId}>RetroAchievements checklist link</label>
        <Input
          id={inputId}
          ref={input}
          inputMode="url"
          autoComplete="off"
          autoCapitalize="none"
          spellCheck={false}
          readOnly={result.isPending || adopting}
          aria-invalid={invalid || undefined}
          aria-describedby={result.isError ? `${inputId}-error` : undefined}
          onChange={(event) => {
            setHasLink(Boolean(event.currentTarget.value.trim()));
            submittedLink.current = '';
            result.reset();
          }}
        />
        <Button
          type="submit"
          size="sm"
          variant="secondary"
          disabled={!hasLink || result.isPending || adopting}
          focusableWhenDisabled
        >
          {result.isPending ? 'Reading link…' : 'Preview checklist'}
        </Button>
      </form>
      {result.isError && (
        <p id={`${inputId}-error`} role="alert">
          {errorMessage(result.error)}
        </p>
      )}
      {result.isSuccess && (
        <ChecklistPage
          key={result.submittedAt}
          preview={result.data}
          checkRoutes={
            checkRoutes && ((offset) => checkRoutes(submittedLink.current, offset, PAGE_SIZE))
          }
          actions={
            result.data.kind === 'game' &&
            adopt && (
              <RetroAchievementsChecklistAdoption
                adopt={adopt}
                readLink={() => submittedLink.current}
                mutationKey={adoptionKey}
                clientId={clientId}
              />
            )
          }
        />
      )}
    </section>
  );
}

function ChecklistPage({
  preview,
  checkRoutes,
  actions,
}: {
  preview: Preview;
  checkRoutes: ((offset: number) => ReturnType<CheckRoutes>) | null;
  actions: ReactNode;
}) {
  const [page, setPage] = useState(0);
  const id = useId();
  const queryClient = useQueryClient();
  const count = preview.groups.reduce((total, group) => total + group.references.length, 0);
  const offset = page * PAGE_SIZE;
  const end = Math.min(count, offset + PAGE_SIZE);
  const mutationKey = ['check-ra-checklist-saved-routes', id, offset] as const;
  const checking = useIsMutating({ mutationKey, exact: true }) > 0;
  const routes = useMutation({
    mutationKey,
    mutationFn: (position: number) => checkRoutes?.(position) ?? Promise.resolve([]),
    networkMode: 'always',
    retry: false,
    gcTime: 0,
  });
  const statuses = new Map(routes.data?.map(({ pageIndex, status }) => [pageIndex, status]));
  let groupOffset = 0;
  const groups = preview.groups.flatMap((group, index) => {
    const first = Math.max(0, offset - groupOffset);
    const last = Math.min(group.references.length, end - groupOffset);
    const pageIndex = groupOffset + first - offset;
    groupOffset += group.references.length;
    return first < last
      ? [{ ...group, index, first, pageIndex, references: group.references.slice(first, last) }]
      : [];
  });
  const kind = preview.kind === 'game' ? 'Game checklist' : 'Achievement checklist';
  const hasSetReferences = groups.some((group) =>
    group.references.some((reference) => reference.kind === 'game_set'),
  );

  function changePage(next: number) {
    routes.reset();
    setPage(next);
  }

  return (
    <div className="ra-checklist-page">
      <p role="status">
        {kind} for <bdi>{preview.targetAccount}</bdi> · {offset + 1}–{end} of {count}
      </p>
      {checkRoutes && hasSetReferences && (
        <div className="ra-checklist-route-check">
          <Button
            type="button"
            size="sm"
            variant="secondary"
            disabled={checking}
            focusableWhenDisabled
            onClick={() => {
              if (!queryClient.isMutating({ mutationKey, exact: true })) routes.mutate(offset);
            }}
          >
            {checking
              ? 'Checking saved set routes…'
              : routes.isError
                ? 'Retry saved set routes'
                : 'Check saved set routes on this page'}
          </Button>
          {routes.isError && <p role="alert">{errorMessage(routes.error)}</p>}
          {routes.isSuccess && <p role="status">Checked saved set routes for this page.</p>}
        </div>
      )}
      {actions}
      {groups.map(({ heading, index, first, pageIndex, references }) => (
        <div key={index}>
          {heading && (
            <h3>
              <bdi>{heading}</bdi>
            </h3>
          )}
          <ol start={first + 1}>
            {references.map((reference, position) => (
              <li key={first + position}>
                {referenceLabel(reference)}
                <ChecklistRouteStatus status={statuses.get(pageIndex + position)} />
              </li>
            ))}
          </ol>
        </div>
      ))}
      {count > PAGE_SIZE && (
        <LibraryPageNavigation
          label="Checklist pages"
          first={page > 0 ? () => changePage(0) : undefined}
          prev={page > 0 ? () => changePage(page - 1) : undefined}
          next={end < count ? () => changePage(page + 1) : undefined}
        />
      )}
    </div>
  );
}

function ChecklistRouteStatus({ status }: { status: RouteStatus | undefined }) {
  if (!status) return null;
  return (
    <span className="ra-checklist-route-status">
      {status.kind === 'saved' ? (
        <>
          Saved backing game {status.backingGameId} ·{' '}
          <time dateTime={status.capturedAt}>{formatDate(status.capturedAt)}</time>
        </>
      ) : status.kind === 'ambiguous_group' ? (
        'This group names more than one game for this set.'
      ) : (
        'No saved route for this game and set.'
      )}
    </span>
  );
}
