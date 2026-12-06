import { useIsMutating, useMutation, useQueryClient } from '@tanstack/react-query';
import { useId, useLayoutEffect, useRef, useState } from 'react';

import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';

import { ApplicationError, errorMessage } from '../lib/errors';
import { applicationKeys, type ManualShelvesClient } from '../lib/library-queries';

export function ManualShelfCreate({
  clientId,
  createShelf,
  onOpen,
}: {
  clientId: string;
  createShelf: ManualShelvesClient['create'];
  onOpen: (shelfId: string) => void;
}) {
  const id = useId();
  const trigger = useRef<HTMLButtonElement>(null);
  const input = useRef<HTMLInputElement>(null);
  const form = useRef<HTMLFormElement>(null);
  const open = useRef<HTMLButtonElement>(null);
  const focus = useRef<'form' | 'trigger' | 'result' | null>(null);
  const [editing, setEditing] = useState(false);
  const [name, setName] = useState('');
  const queryClient = useQueryClient();
  const key = applicationKeys.manualShelves(clientId);
  const mutationKey = [...key, 'create'] as const;
  const pending = useIsMutating({ mutationKey, exact: true }) > 0;
  const create = useMutation({
    mutationKey,
    mutationFn: createShelf,
    networkMode: 'always',
    retry: false,
    gcTime: 0,
    onSuccess: async () => {
      const lists = { queryKey: [...key, 'list', false] };
      await queryClient.cancelQueries(lists);
      void queryClient.invalidateQueries(lists);
      if (!form.current) return;
      if (form.current.contains(document.activeElement)) focus.current = 'result';
      setName('');
      setEditing(false);
    },
  });
  const created = create.data;
  const invalidName =
    create.error instanceof ApplicationError && create.error.code === 'invalid_ra_library_shelf';

  useLayoutEffect(() => {
    const target =
      focus.current === 'form'
        ? input.current
        : focus.current === 'trigger'
          ? trigger.current
          : focus.current === 'result'
            ? open.current
            : null;
    if (target) {
      focus.current = null;
      target.focus();
    }
  }, [editing, create.isSuccess]);

  function close() {
    if (queryClient.isMutating({ mutationKey, exact: true })) return;
    focus.current = 'trigger';
    setEditing(false);
    setName('');
    create.reset();
  }

  return (
    <div className="manual-shelf-create">
      {editing ? (
        <form
          ref={form}
          onSubmit={(event) => {
            event.preventDefault();
            if (name.trim() && !queryClient.isMutating({ mutationKey, exact: true })) {
              create.mutate(name);
            }
          }}
        >
          <label htmlFor={id}>Shelf name</label>
          <Input
            ref={input}
            id={id}
            value={name}
            readOnly={pending}
            aria-invalid={invalidName || undefined}
            aria-describedby={create.isError ? `${id}-error` : undefined}
            onChange={(event) => {
              if (queryClient.isMutating({ mutationKey, exact: true })) return;
              setName(event.currentTarget.value);
              if (create.isError) create.reset();
            }}
          />
          <div className="manual-shelf-create-actions">
            <Button
              type="submit"
              size="sm"
              disabled={pending || !name.trim()}
              focusableWhenDisabled
            >
              {pending ? 'Creating shelf…' : 'Create shelf'}
            </Button>
            <Button
              type="button"
              size="sm"
              variant="secondary"
              disabled={pending}
              focusableWhenDisabled
              onClick={close}
            >
              Cancel
            </Button>
          </div>
          {create.isError && (
            <p id={`${id}-error`} role="alert">
              {errorMessage(create.error)}
            </p>
          )}
        </form>
      ) : (
        <Button
          ref={trigger}
          type="button"
          size="sm"
          variant="secondary"
          disabled={pending}
          focusableWhenDisabled
          onClick={() => {
            create.reset();
            focus.current = 'form';
            setEditing(true);
          }}
        >
          New shelf
        </Button>
      )}
      {!editing && created && (
        <div className="manual-shelf-create-actions">
          <p role="status">{created.name} created.</p>
          <Button
            ref={open}
            type="button"
            size="sm"
            variant="link"
            onClick={() => onOpen(created.shelfId)}
          >
            Open shelf
          </Button>
        </div>
      )}
    </div>
  );
}
