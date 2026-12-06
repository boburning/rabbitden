import { useIsMutating, useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { Link } from '@tanstack/react-router';
import { useId, useState } from 'react';

import { Button } from '@/components/ui/button';
import { NativeSelect } from '@/components/ui/native-select';

import { errorMessage } from '../lib/errors';
import { applicationKeys, type ManualShelvesClient } from '../lib/library-queries';
import { LibraryPageNavigation } from './LibraryPageNavigation';

type Shelf = Awaited<ReturnType<ManualShelvesClient['list']>>['shelves'][number];
type Props = {
  clientId: string;
  gameId: number;
  service: ManualShelvesClient;
  membershipBusy: boolean;
  reloadMembership: () => void;
};

export function GameManualShelfPicker(props: Props) {
  const id = useId();
  const [open, setOpen] = useState<boolean | null>(null);

  return (
    <div className="game-manual-shelf-picker">
      <Button
        type="button"
        size="sm"
        variant="secondary"
        aria-expanded={open === true}
        aria-controls={id}
        onClick={() => setOpen((previous) => !previous)}
      >
        Add to shelf
      </Button>
      <div id={id} hidden={!open}>
        {open !== null && <ManualShelfChoices {...props} open={open} />}
      </div>
    </div>
  );
}

function ManualShelfChoices({
  clientId,
  gameId,
  service,
  membershipBusy,
  reloadMembership,
  open,
}: Props & { open: boolean }) {
  const label = useId();
  const [pages, setPages] = useState<string[]>([]);
  const [shelfId, setShelfId] = useState('');
  const after = pages.at(-1) ?? null;
  const queryClient = useQueryClient();
  const key = applicationKeys.manualShelves(clientId);
  const mutationKey = [...key, 'add-game', gameId] as const;
  const busy = useIsMutating({ mutationKey, exact: true }) > 0;
  const blocked = busy || membershipBusy;
  const list = useQuery({
    queryKey: [...key, 'list', false, after ?? undefined],
    queryFn: () => service.list(after, false),
    enabled: open,
    gcTime: 0,
    networkMode: 'always',
    retry: false,
  });
  const add = useMutation({
    mutationKey,
    mutationFn: (shelf: Shelf) => service.addGame(shelf.shelfId, gameId),
    networkMode: 'always',
    retry: false,
    gcTime: 0,
    onSuccess: async (_added, shelf) => {
      const games = { queryKey: [...key, 'games', shelf.shelfId] };
      await queryClient.cancelQueries(games);
      void queryClient.invalidateQueries(games);
    },
  });
  const shelves = list.data?.shelves ?? [];
  const selected = shelves.find((shelf) => shelf.shelfId === shelfId);
  const next = list.data?.nextAfterShelfId;
  const receipt = add.isSuccess ? add.variables : null;

  function changePage(path: string[]) {
    setShelfId('');
    add.reset();
    setPages(path);
  }

  return (
    <>
      {list.isPending && <p role="status">Opening manual shelves…</p>}
      {list.isError && (
        <p role="alert">
          {list.data
            ? 'Couldn’t refresh manual shelves. Showing the last loaded choices.'
            : 'Couldn’t open manual shelves.'}{' '}
          {errorMessage(list.error)}
        </p>
      )}
      {list.isSuccess && !after && shelves.length === 0 && (
        <p>
          There are no active manual shelves.{' '}
          <Link to="/library" search={{ manualShelf: 'all' }}>
            Manage shelves
          </Link>
        </p>
      )}
      {shelves.length > 0 && (
        <form
          onSubmit={(event) => {
            event.preventDefault();
            if (selected && !blocked && !queryClient.isMutating({ mutationKey, exact: true })) {
              add.mutate(selected);
            }
          }}
        >
          <label htmlFor={label}>Manual shelf</label>
          <NativeSelect
            id={label}
            disabled={blocked}
            value={selected?.shelfId ?? ''}
            onChange={(event) => {
              setShelfId(event.currentTarget.value);
              add.reset();
            }}
          >
            <option value="">Choose a shelf</option>
            {shelves.map((shelf) => (
              <option key={shelf.shelfId} value={shelf.shelfId}>
                {shelf.name}
              </option>
            ))}
          </NativeSelect>
          <Button type="submit" size="sm" disabled={blocked || !selected} focusableWhenDisabled>
            {busy ? 'Adding game…' : 'Add game'}
          </Button>
        </form>
      )}
      {(after || next) && (
        <LibraryPageNavigation
          label="Manual shelf pages"
          first={!blocked && after ? () => changePage([]) : undefined}
          prev={!blocked && after ? () => changePage(pages.slice(0, -1)) : undefined}
          next={!blocked && next ? () => changePage([...pages, next]) : undefined}
        />
      )}
      {add.isError && <p role="alert">Couldn’t add the game. {errorMessage(add.error)}</p>}
      {(list.isError || add.isError) && (
        <Button
          type="button"
          size="sm"
          variant="secondary"
          disabled={blocked || list.isFetching}
          focusableWhenDisabled
          onClick={() => {
            reloadMembership();
            setShelfId('');
            add.reset();
            void list.refetch();
          }}
        >
          Reload shelves
        </Button>
      )}
      {receipt && (
        <div className="game-manual-shelf-receipt">
          <p role="status">
            {add.data ? `Added to ${receipt.name}.` : `Already on ${receipt.name}.`}
          </p>
          <Link to="/library" search={{ manualShelf: receipt.shelfId }}>
            Open shelf
          </Link>
        </div>
      )}
    </>
  );
}
