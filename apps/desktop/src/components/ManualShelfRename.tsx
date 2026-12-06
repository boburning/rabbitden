import { useIsMutating, useMutation, useQueryClient } from '@tanstack/react-query';
import { useId, useLayoutEffect, useRef, useState } from 'react';

import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';

import { errorMessage } from '../lib/errors';
import { applicationKeys, type ManualShelvesClient } from '../lib/library-queries';

type ShelfPage = Awaited<ReturnType<ManualShelvesClient['list']>>;
type ShelfGames = Awaited<ReturnType<ManualShelvesClient['games']>>;
type Draft = { expected: string; name: string };

export function ManualShelfRename({
  clientId,
  shelf,
  renameShelf,
}: {
  clientId: string;
  shelf: ShelfGames['shelf'];
  renameShelf: ManualShelvesClient['rename'];
}) {
  const id = useId();
  const form = useRef<HTMLFormElement>(null);
  const trigger = useRef<HTMLButtonElement>(null);
  const input = useRef<HTMLInputElement>(null);
  const focus = useRef<'input' | 'trigger' | null>(null);
  const [draft, setDraft] = useState<Draft | null>(null);
  const query = useQueryClient();
  const key = applicationKeys.manualShelves(clientId);
  const mutationKey = [...key, 'rename', shelf.shelfId] as const;
  const pending = useIsMutating({ mutationKey, exact: true }) > 0;
  const rename = useMutation({
    mutationKey,
    mutationFn: ({ expected, name }: Draft) => renameShelf(shelf.shelfId, expected, name),
    networkMode: 'always',
    retry: false,
    gcTime: 0,
    onSuccess: async (result) => {
      const current = result.shelf;
      const lists = { queryKey: [...key, 'list', false] };
      const games = { queryKey: [...key, 'games', current.shelfId] };
      await Promise.all([query.cancelQueries(lists), query.cancelQueries(games)]);
      query.setQueriesData<ShelfPage>(lists, (page) =>
        page
          ? {
              ...page,
              shelves: page.shelves.map((item) =>
                item.shelfId === current.shelfId ? current : item,
              ),
            }
          : page,
      );
      query.setQueriesData<ShelfGames>(games, (page) =>
        page ? { ...page, shelf: current } : page,
      );
      void query.invalidateQueries(lists);
      void query.invalidateQueries(games);
      if (result.state === 'renamed' && form.current) {
        if (form.current.contains(document.activeElement)) focus.current = 'trigger';
        setDraft(null);
      }
    },
  });
  const conflict = rename.data?.state === 'name_changed' ? rename.data.shelf : null;
  const canSave = draft && draft.name.trim() && draft.name.trim() !== draft.expected && !conflict;

  useLayoutEffect(() => {
    const target =
      focus.current === 'input'
        ? input.current
        : focus.current === 'trigger'
          ? trigger.current
          : null;
    if (target) {
      focus.current = null;
      target.focus();
    }
  }, [draft]);

  return (
    <div className="manual-shelf-rename" data-shelf-detail-control>
      {draft ? (
        <form
          ref={form}
          onSubmit={(event) => {
            event.preventDefault();
            if (canSave && !query.isMutating({ mutationKey, exact: true })) rename.mutate(draft);
          }}
        >
          <label htmlFor={id}>Shelf name</label>
          <Input
            id={id}
            ref={input}
            value={draft.name}
            readOnly={pending}
            aria-describedby={rename.isError || conflict ? `${id}-problem` : undefined}
            onChange={(event) => {
              if (query.isMutating({ mutationKey, exact: true })) return;
              setDraft({ ...draft, name: event.currentTarget.value });
              if (rename.isError) rename.reset();
            }}
          />
          <div className="manual-shelf-rename-actions">
            <Button type="submit" size="sm" disabled={pending || !canSave} focusableWhenDisabled>
              {pending ? 'Saving name…' : 'Save name'}
            </Button>
            <Button
              type="button"
              size="sm"
              variant="secondary"
              disabled={pending}
              focusableWhenDisabled
              onClick={() => {
                if (query.isMutating({ mutationKey, exact: true })) return;
                focus.current = 'trigger';
                setDraft(null);
                rename.reset();
              }}
            >
              Cancel
            </Button>
          </div>
          {rename.isError && (
            <p id={`${id}-problem`} role="alert">
              Couldn’t rename the shelf. {errorMessage(rename.error)}
            </p>
          )}
          {conflict && (
            <>
              <p id={`${id}-problem`} role="alert">
                The saved shelf name changed. Your draft is still here.
              </p>
              <Button
                type="button"
                variant="secondary"
                size="sm"
                onClick={() => {
                  focus.current = 'input';
                  setDraft({ expected: shelf.name, name: shelf.name });
                  rename.reset();
                }}
              >
                Load saved name
              </Button>
            </>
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
            rename.reset();
            focus.current = 'input';
            setDraft({ expected: shelf.name, name: shelf.name });
          }}
        >
          Rename shelf
        </Button>
      )}
      {rename.data?.state === 'renamed' && <p role="status">Shelf renamed.</p>}
    </div>
  );
}
