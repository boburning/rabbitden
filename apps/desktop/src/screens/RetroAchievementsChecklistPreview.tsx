import { useMutation, useQueryClient } from '@tanstack/react-query';
import { useId, useRef, useState } from 'react';

import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';

import { LibraryPageNavigation } from '../components/LibraryPageNavigation';
import type { ApplicationClient } from '../lib/application-client';
import { ApplicationError, errorMessage } from '../lib/errors';

type PreviewLink = NonNullable<ApplicationClient['previewRaChecklistLink']>;
type Preview = Awaited<ReturnType<PreviewLink>>;
type Reference = Preview['groups'][number]['references'][number];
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

export function RetroAchievementsChecklistPreview({ preview }: { preview: PreviewLink }) {
  const id = useId();
  const inputId = useId();
  const input = useRef<HTMLInputElement>(null);
  const [hasLink, setHasLink] = useState(false);
  const queryClient = useQueryClient();
  const mutationKey = ['preview-ra-checklist-link', inputId] as const;
  const result = useMutation({
    mutationKey,
    networkMode: 'always',
    retry: false,
    gcTime: 0,
    // A pasted URL may contain private material. Keep it out of cached variables.
    mutationFn: () => preview(input.current?.value ?? ''),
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
          readOnly={result.isPending}
          aria-invalid={invalid || undefined}
          aria-describedby={result.isError ? `${inputId}-error` : undefined}
          onChange={(event) => {
            setHasLink(Boolean(event.currentTarget.value.trim()));
            result.reset();
          }}
        />
        <Button
          type="submit"
          size="sm"
          variant="secondary"
          disabled={!hasLink || result.isPending}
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
      {result.isSuccess && <ChecklistPage key={result.submittedAt} preview={result.data} />}
    </section>
  );
}

function ChecklistPage({ preview }: { preview: Preview }) {
  const [page, setPage] = useState(0);
  const count = preview.groups.reduce((total, group) => total + group.references.length, 0);
  const offset = page * PAGE_SIZE;
  const end = Math.min(count, offset + PAGE_SIZE);
  let groupOffset = 0;
  const groups = preview.groups.flatMap((group, index) => {
    const first = Math.max(0, offset - groupOffset);
    const last = Math.min(group.references.length, end - groupOffset);
    groupOffset += group.references.length;
    return first < last
      ? [{ ...group, index, first, references: group.references.slice(first, last) }]
      : [];
  });
  const kind = preview.kind === 'game' ? 'Game checklist' : 'Achievement checklist';

  return (
    <div className="ra-checklist-page">
      <p role="status">
        {kind} for <bdi>{preview.targetAccount}</bdi> · {offset + 1}–{end} of {count}
      </p>
      {groups.map(({ heading, index, first, references }) => (
        <div key={index}>
          {heading && (
            <h3>
              <bdi>{heading}</bdi>
            </h3>
          )}
          <ol start={first + 1}>
            {references.map((reference, position) => (
              <li key={first + position}>{referenceLabel(reference)}</li>
            ))}
          </ol>
        </div>
      ))}
      {count > PAGE_SIZE && (
        <LibraryPageNavigation
          label="Checklist pages"
          first={page > 0 ? () => setPage(0) : undefined}
          prev={page > 0 ? () => setPage(page - 1) : undefined}
          next={end < count ? () => setPage(page + 1) : undefined}
        />
      )}
    </div>
  );
}
