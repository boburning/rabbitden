import { useIsMutating, useMutation, useQueryClient } from '@tanstack/react-query';
import { Link } from '@tanstack/react-router';
import { useId, useRef, useState } from 'react';

import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';

import type { ApplicationClient } from '../lib/application-client';
import { ApplicationError, errorMessage } from '../lib/errors';
import { applicationKeys } from '../lib/library-queries';

type AdoptChecklist = NonNullable<ApplicationClient['adoptRaGameChecklist']>;

function invalidName(error: unknown) {
  return error instanceof ApplicationError && error.code === 'invalid_ra_library_shelf';
}

export function RetroAchievementsChecklistAdoption({
  adopt,
  readLink,
  mutationKey,
  clientId,
}: {
  adopt: AdoptChecklist;
  readLink: () => string;
  mutationKey: readonly [string, string];
  clientId: string;
}) {
  const id = useId();
  const [open, setOpen] = useState(false);
  const [hasName, setHasName] = useState(false);
  const name = useRef<HTMLInputElement>(null);
  const submit = useRef<HTMLButtonElement>(null);
  const queryClient = useQueryClient();
  const pending = useIsMutating({ mutationKey, exact: true }) > 0;
  const result = useMutation({
    mutationKey,
    mutationFn: () => adopt(name.current?.value ?? '', readLink()),
    networkMode: 'always',
    retry: false,
    gcTime: 0,
    onError: (error) => {
      if (invalidName(error) && document.activeElement === submit.current) name.current?.focus();
    },
    onSuccess: () => {
      const reads = { queryKey: applicationKeys.manualShelves(clientId) };
      void queryClient.cancelQueries(reads).then(() => queryClient.invalidateQueries(reads));
    },
  });

  return (
    <section className="ra-checklist-adoption" aria-labelledby={id}>
      <Button
        id={id}
        type="button"
        size="sm"
        variant="secondary"
        aria-expanded={open}
        aria-controls={`${id}-fields`}
        disabled={pending}
        focusableWhenDisabled
        onClick={() => {
          if (open) {
            setHasName(false);
            result.reset();
          }
          setOpen(!open);
        }}
      >
        Save as a manual shelf
      </Button>
      <div id={`${id}-fields`} hidden={!open}>
        {open && (
          <form
            onSubmit={(event) => {
              event.preventDefault();
              if (
                name.current?.value.trim() &&
                !queryClient.isMutating({ mutationKey, exact: true })
              ) {
                result.mutate();
              }
            }}
          >
            <p>
              Games already saved to Library appear on the shelf. Other references stay in the saved
              checklist.
            </p>
            <label htmlFor={`${id}-name`}>Shelf name</label>
            <Input
              ref={name}
              id={`${id}-name`}
              autoComplete="off"
              readOnly={pending}
              aria-invalid={invalidName(result.error) || undefined}
              aria-describedby={result.isError ? `${id}-error` : undefined}
              onChange={(event) => {
                setHasName(Boolean(event.currentTarget.value.trim()));
                result.reset();
              }}
            />
            <Button
              ref={submit}
              type="submit"
              size="sm"
              disabled={!hasName || pending}
              focusableWhenDisabled
            >
              {pending ? 'Saving shelf…' : 'Save checklist to shelf'}
            </Button>
            {result.isError && (
              <p role="alert" id={`${id}-error`}>
                {errorMessage(result.error)}
              </p>
            )}
            {result.isSuccess && result.data.archived && (
              <p role="status">
                Checklist already saved to the archived shelf <bdi>{result.data.shelf.name}</bdi>.
              </p>
            )}
            {result.isSuccess && !result.data.archived && (
              <>
                <p role="status">
                  Checklist saved to <bdi>{result.data.shelf.name}</bdi>.
                </p>
                <Link
                  className="text-button"
                  to="/library"
                  search={{ manualShelf: result.data.shelf.shelfId }}
                >
                  Open shelf
                </Link>
              </>
            )}
          </form>
        )}
      </div>
    </section>
  );
}
