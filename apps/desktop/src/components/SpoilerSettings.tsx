import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useId } from 'react';

import { errorMessage } from '../lib/errors';
import {
  applicationKeys,
  type BlindModeClient,
  blindModeQueryOptions,
} from '../lib/library-queries';
import { Button } from './ui/button';

/** The global Blind choice. Turning it on closes open spoiler reveals in every consumer. */
export function SpoilerSettings({
  clientId,
  service,
}: {
  clientId: string;
  service: BlindModeClient;
}) {
  const id = useId();
  const queryClient = useQueryClient();
  const blind = useQuery(blindModeQueryOptions(clientId, service));
  const save = useMutation({
    mutationFn: (enabled: boolean) => service.save(enabled),
    networkMode: 'always',
    retry: false,
    // A read that started before the save must not replace the saved choice.
    onMutate: () => queryClient.cancelQueries({ queryKey: applicationKeys.blindMode(clientId) }),
    onSuccess: (mode) => queryClient.setQueryData(applicationKeys.blindMode(clientId), mode),
  });
  const enabled = save.isPending ? save.variables : (blind.data?.enabled ?? false);
  return (
    <details className="appearance-settings">
      <summary>Spoilers</summary>
      <label className="appearance-toggle">
        <input
          type="checkbox"
          checked={enabled}
          aria-disabled={!blind.isSuccess || save.isPending || undefined}
          aria-describedby={`${id}-help ${id}-message`}
          onChange={(event) => {
            if (blind.isSuccess && !save.isPending) save.mutate(event.currentTarget.checked);
          }}
        />
        Blind
      </label>
      <div className="appearance-toggle-help" id={`${id}-help`}>
        Hides spoiler memories in lists and closes any that are open. You can still open one memory
        at a time.
      </div>
      <div id={`${id}-message`} role="status">
        {blind.isError && (
          <p>
            Could not read the Blind choice. {errorMessage(blind.error)}{' '}
            <Button
              type="button"
              variant="link"
              disabled={blind.isFetching}
              focusableWhenDisabled
              onClick={() => void blind.refetch()}
            >
              Read the Blind choice again
            </Button>
          </p>
        )}
        {save.isError && <p>Could not save the Blind choice. {errorMessage(save.error)}</p>}
      </div>
    </details>
  );
}
