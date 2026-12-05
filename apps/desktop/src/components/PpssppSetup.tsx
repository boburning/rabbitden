import { useIsMutating, useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useRouterState } from '@tanstack/react-router';
import { useEffect, useRef } from 'react';

import { Button } from '@/components/ui/button';

import { errorMessage } from '../lib/errors';
import { savedPpssppArchiveOptions, type PpssppPlayClient } from '../lib/library-queries';

export function PpssppSetup({
  clientId,
  service,
}: {
  clientId: string;
  service: PpssppPlayClient;
}) {
  const cache = useQueryClient();
  const heading = useRef<HTMLHeadingElement>(null);
  const focusHeading = useRouterState({
    select: ({ resolvedLocation }) => resolvedLocation?.hash === 'ppsspp-setup',
  });
  const options = savedPpssppArchiveOptions(clientId, service);
  const saved = useQuery(options);
  const mutationKey = ['save-ppsspp-archive', clientId] as const;
  const saving = useIsMutating({ mutationKey, exact: true }) > 0;
  const save = useMutation({
    mutationKey,
    mutationFn: service.chooseAndSaveArchive,
    networkMode: 'always',
    retry: false,
    onSuccess: async (archive) => {
      if (archive === null) return;
      await cache.cancelQueries({ queryKey: options.queryKey, exact: true });
      cache.setQueryData(options.queryKey, archive);
    },
  });

  useEffect(() => {
    if (focusHeading) heading.current?.focus();
  }, [focusHeading]);

  return (
    <section className="ppsspp-setup" aria-labelledby="ppsspp-setup">
      <h2 id="ppsspp-setup" tabIndex={-1} ref={heading}>
        PPSSPP setup
      </h2>
      <p>Choose the official PPSSPP 1.20.4 Windows x64 portable ZIP.</p>
      <div className="emulator-setup-file">
        {saved.data !== undefined && (
          <p className={saved.data ? 'path-text' : undefined}>{saved.data ?? 'No ZIP saved'}</p>
        )}
        <Button
          type="button"
          variant="secondary"
          disabled={saving || saved.isPending}
          focusableWhenDisabled
          onClick={() => {
            if (!cache.isMutating({ mutationKey, exact: true })) save.mutate();
          }}
        >
          Choose PPSSPP ZIP
        </Button>
      </div>
      <Button
        type="button"
        size="sm"
        variant="link"
        disabled={saving || saved.isFetching}
        focusableWhenDisabled
        onClick={() => void saved.refetch()}
      >
        Reload saved ZIP
      </Button>
      <div className="emulator-setup-status" role="status">
        {saving ? (
          <p>Checking the PPSSPP archive…</p>
        ) : saved.isPending && saved.isFetching ? (
          <p>Opening saved PPSSPP setup…</p>
        ) : saved.isFetching ? (
          <p>Reloading the saved PPSSPP ZIP…</p>
        ) : saved.error ? (
          <p className="recovery-error">
            {saved.data === undefined
              ? 'Could not read the saved PPSSPP ZIP. '
              : 'Could not reload the saved PPSSPP ZIP. '}
            {errorMessage(saved.error)}
          </p>
        ) : save.data ? (
          <p>PPSSPP archive saved on this device.</p>
        ) : null}
        {!saving && save.error && <p className="recovery-error">{errorMessage(save.error)}</p>}
      </div>
    </section>
  );
}
