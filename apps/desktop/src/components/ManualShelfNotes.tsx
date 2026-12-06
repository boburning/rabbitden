import { useIsMutating, useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useId, useLayoutEffect, useRef, useState } from 'react';

import { Button } from '@/components/ui/button';

import { ApplicationError, errorMessage } from '../lib/errors';
import { applicationKeys, type ManualShelvesClient } from '../lib/library-queries';

const MAX_NOTE_BYTES = 64 * 1024;

type Props = {
  clientId: string;
  shelfId: string;
  service: NonNullable<ManualShelvesClient['notes']>;
};

type Draft = { previous: string; text: string };

function shelfUnavailable(error: unknown) {
  return error instanceof ApplicationError && error.code === 'invalid_ra_library_shelf';
}

export function ManualShelfNotes({
  canOpen,
  onUnavailableClose,
  ...props
}: Props & { canOpen: boolean; onUnavailableClose: () => void }) {
  const [open, setOpen] = useState(false);
  const button = useRef<HTMLButtonElement>(null);
  const restoreFocus = useRef(false);

  useLayoutEffect(() => {
    if (!open && restoreFocus.current) {
      restoreFocus.current = false;
      if (button.current) button.current.focus();
      else onUnavailableClose();
    }
  }, [open, onUnavailableClose]);

  if (!open && !canOpen) return null;

  return (
    <div className="manual-shelf-notes" data-shelf-detail-control={open ? undefined : true}>
      {open ? (
        <ShelfNoteEditor
          {...props}
          onClose={() => {
            restoreFocus.current = true;
            setOpen(false);
          }}
        />
      ) : (
        <Button
          type="button"
          size="sm"
          variant="secondary"
          ref={button}
          onClick={() => setOpen(true)}
        >
          Edit private note
        </Button>
      )}
    </div>
  );
}

function ShelfNoteEditor({ clientId, shelfId, service, onClose }: Props & { onClose: () => void }) {
  const headingId = useId();
  const fieldId = useId();
  const heading = useRef<HTMLHeadingElement>(null);
  const field = useRef<HTMLTextAreaElement>(null);
  const [draft, setDraft] = useState<Draft | null>(null);
  const cache = useQueryClient();
  const key = [...applicationKeys.manualShelves(clientId), 'private-note', shelfId] as const;
  const queryKey = [...key, headingId] as const;
  const mutationKey = [...key, 'save'] as const;
  const saving = useIsMutating({ mutationKey, exact: true }) > 0;
  const note = useQuery({
    queryKey,
    queryFn: () => service.read(shelfId),
    enabled: !saving,
    networkMode: 'always',
    retry: false,
    gcTime: 0,
    staleTime: Infinity,
  });
  const save = useMutation({
    mutationKey,
    mutationFn: ({ previous, text }: Draft) => service.save(shelfId, previous, text),
    networkMode: 'always',
    retry: false,
    gcTime: 0,
    onSuccess: (result, { text }) => {
      if (result === 'saved' && cache.getQueryState(queryKey)) {
        cache.setQueryData(queryKey, text);
        setDraft(null);
      }
    },
  });
  const conflict = save.data === 'notes_changed';
  const unavailable = shelfUnavailable(note.error) || shelfUnavailable(save.error);
  const text = draft?.text ?? note.data ?? '';
  const tooLong = new TextEncoder().encode(text).length > MAX_NOTE_BYTES;
  const dirty = draft !== null && draft.text !== draft.previous;
  const clearing = dirty && text.length === 0;
  const canSave =
    dirty && !saving && note.isSuccess && !note.isFetching && !conflict && !unavailable && !tooLong;

  useLayoutEffect(() => {
    heading.current?.focus();
  }, []);

  async function reload() {
    (field.current ?? heading.current)?.focus();
    const result = await note.refetch();
    if (result.isSuccess) {
      setDraft(null);
      save.reset();
    }
  }

  return (
    <section aria-labelledby={headingId}>
      <h3 id={headingId} ref={heading} tabIndex={-1}>
        Private shelf note
      </h3>
      {note.isPending && <p role="status">Opening the saved note…</p>}
      {unavailable ? (
        <p role="alert">This active shelf is unavailable.</p>
      ) : (
        <>
          {note.isError && (
            <p role="alert">Couldn’t open the saved note. {errorMessage(note.error)}</p>
          )}
          {save.isError && <p role="alert">{errorMessage(save.error)}</p>}
        </>
      )}
      {save.data === 'saved' && (
        <p role="status">{save.variables.text ? 'Private note saved.' : 'Private note cleared.'}</p>
      )}
      {conflict && <p role="alert">The saved note changed. Your draft is still here.</p>}
      {(note.data !== undefined || draft !== null) && (
        <form
          onSubmit={(event) => {
            event.preventDefault();
            if (canSave && !cache.isMutating({ mutationKey, exact: true })) save.mutate(draft);
          }}
        >
          <label htmlFor={fieldId}>Private note</label>
          <textarea
            id={fieldId}
            ref={field}
            className="ui-input"
            rows={4}
            value={text}
            readOnly={saving || note.isFetching || unavailable}
            onChange={(event) => {
              if (
                cache.isMutating({ mutationKey, exact: true }) ||
                note.isFetching ||
                note.data === undefined
              )
                return;
              setDraft({ previous: draft?.previous ?? note.data, text: event.currentTarget.value });
              if (!conflict) save.reset();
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
            {saving ? 'Saving note…' : clearing ? 'Clear saved note' : 'Save note'}
          </Button>
        </form>
      )}
      {(note.isError || conflict || unavailable) && (
        <Button
          type="button"
          size="sm"
          variant="secondary"
          disabled={note.isFetching || saving}
          focusableWhenDisabled
          onClick={() => void reload()}
        >
          {dirty ? 'Discard draft and load saved note' : 'Retry saved note'}
        </Button>
      )}
      <Button
        type="button"
        size="sm"
        variant="link"
        disabled={saving}
        focusableWhenDisabled
        onClick={onClose}
      >
        {dirty ? 'Discard draft and close' : 'Close note'}
      </Button>
    </section>
  );
}
