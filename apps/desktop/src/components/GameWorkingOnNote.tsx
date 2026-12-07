import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useEffect, useId, useLayoutEffect, useRef, useState } from 'react';

import { Button } from '@/components/ui/button';

import { ApplicationError, errorMessage } from '../lib/errors';
import { applicationKeys, type RaWorkingOnNotesClient } from '../lib/library-queries';

const MAX_NOTE_BYTES = 64 * 1024;

function profileChanged(error: unknown) {
  return error instanceof ApplicationError && error.code === 'invalid_ra_account_identifier';
}

export function GameWorkingOnNote({
  id,
  clientId,
  gameId,
  setId,
  accountUlid,
  achievementId,
  service,
  onClose,
  onScopeClosed,
  onProfileChanged,
}: {
  id: string;
  clientId: string;
  gameId: number;
  setId: number;
  accountUlid: string;
  achievementId: number;
  service: RaWorkingOnNotesClient;
  onClose: () => void;
  onScopeClosed: () => void;
  onProfileChanged: (restoreFocus: boolean) => void;
}) {
  const headingId = useId();
  const textId = useId();
  const region = useRef<HTMLElement>(null);
  const heading = useRef<HTMLHeadingElement>(null);
  const editorOpen = useRef(false);
  const writeInProgress = useRef(false);
  const cache = useQueryClient();
  const [draft, setDraft] = useState<{ previous: string | null; text: string } | null>(null);
  const queryKey = [
    ...applicationKeys.raChecks(clientId),
    'working-on-note',
    gameId,
    setId,
    accountUlid,
    achievementId,
    headingId,
  ] as const;
  const note = useQuery({
    queryKey,
    queryFn: () => service.read(gameId, setId, accountUlid, achievementId),
    gcTime: 0,
    staleTime: Infinity,
    networkMode: 'always',
    retry: false,
  });
  const save = useMutation({
    mutationFn: ({ previous, text }: { previous: string | null; text: string }) =>
      service.save(gameId, setId, accountUlid, achievementId, previous, text),
    gcTime: 0,
    networkMode: 'always',
    retry: false,
    onSuccess: async (result, { text }) => {
      if (result === 'saved' && editorOpen.current) {
        await cache.cancelQueries({ queryKey, exact: true });
        if (!editorOpen.current) return;
        cache.setQueryData(queryKey, text.length === 0 ? null : text);
        setDraft(null);
      }
    },
    onSettled: () => {
      writeInProgress.current = false;
    },
  });
  const stale = profileChanged(note.error) || profileChanged(save.error);
  const text = draft?.text ?? note.data ?? '';
  const tooLong = new TextEncoder().encode(text).length > MAX_NOTE_BYTES;
  const clearing = text.length === 0 && typeof draft?.previous === 'string';
  const submittedClear = save.variables?.text === '';
  const canSave =
    note.isSuccess &&
    !note.isFetching &&
    !save.isPending &&
    save.data !== 'note_changed' &&
    (text.length !== 0 || clearing) &&
    !tooLong &&
    draft !== null &&
    text !== draft.previous;

  useLayoutEffect(() => {
    editorOpen.current = true;
    heading.current?.focus();
    return () => {
      editorOpen.current = false;
    };
  }, []);

  useLayoutEffect(() => {
    const container = region.current;
    return () => {
      if (container?.contains(document.activeElement)) onScopeClosed();
    };
  }, [onScopeClosed]);

  useEffect(() => {
    if (stale) {
      onProfileChanged(
        Boolean(region.current?.contains(document.activeElement)) ||
          document.activeElement === document.body,
      );
    }
  }, [stale, onProfileChanged]);

  async function reload() {
    heading.current?.focus({ preventScroll: true });
    const refreshed = await note.refetch();
    if (refreshed.isSuccess) {
      setDraft(null);
      save.reset();
    }
  }

  return (
    <section id={id} ref={region} className="ra-working-on-note" aria-labelledby={headingId}>
      <h3 id={headingId} ref={heading} tabIndex={-1}>
        Private note for achievement {achievementId}
      </h3>
      {note.isPending && <p role="status">Opening the saved note…</p>}
      {!stale && note.isError && (
        <p role="status">Couldn’t open the saved note. {errorMessage(note.error)}</p>
      )}
      {!stale && save.isError && (
        <p role="status">
          {submittedClear ? 'Couldn’t clear the note.' : 'Couldn’t save the note.'}{' '}
          {errorMessage(save.error)}
        </p>
      )}
      {!stale && save.isSuccess && (
        <p role="status">
          {save.data === 'saved' &&
            (submittedClear ? 'Private note cleared.' : 'Private note saved.')}
          {save.data === 'objective_unavailable' && 'This objective is no longer in Working on.'}
          {save.data === 'invalid_note_length' && 'Enter a note of at most 64 KiB.'}
          {save.data === 'note_changed' && 'The saved note changed. Your draft is still here.'}
        </p>
      )}
      {!stale && note.data !== undefined && (
        <form
          onSubmit={(event) => {
            event.preventDefault();
            if (canSave && !writeInProgress.current && draft) {
              writeInProgress.current = true;
              save.mutate(draft);
            }
          }}
        >
          <label htmlFor={textId}>Private note</label>
          <textarea
            id={textId}
            className="ui-input"
            rows={4}
            value={text}
            readOnly={save.isPending || note.isFetching}
            onChange={(event) => {
              if (writeInProgress.current || note.isFetching || note.data === undefined) return;
              const previous = draft === null ? note.data : draft.previous;
              setDraft({ previous, text: event.currentTarget.value });
              if (save.data !== 'note_changed') save.reset();
            }}
          />
          {tooLong && <p>Enter a note of at most 64 KiB.</p>}
          <Button
            type="submit"
            size="sm"
            variant="secondary"
            disabled={!canSave}
            focusableWhenDisabled
          >
            {save.isPending
              ? submittedClear
                ? 'Clearing note…'
                : 'Saving note…'
              : clearing
                ? 'Clear saved note'
                : 'Save note'}
          </Button>
        </form>
      )}
      <div className="ra-check-actions">
        {!stale && (note.isError || save.data === 'note_changed') && (
          <Button
            type="button"
            size="sm"
            variant="secondary"
            disabled={note.isFetching || save.isPending}
            focusableWhenDisabled
            onClick={() => void reload()}
          >
            {draft === null ? 'Retry saved note' : 'Discard draft and load saved note'}
          </Button>
        )}
        <Button
          type="button"
          variant="link"
          size="sm"
          disabled={save.isPending}
          focusableWhenDisabled
          onClick={() => {
            if (!writeInProgress.current) onClose();
          }}
        >
          Close note
        </Button>
      </div>
    </section>
  );
}
