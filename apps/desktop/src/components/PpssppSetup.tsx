import type { PpssppPackage } from '@rabbitden/contracts';
import { useIsMutating, useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useRouterState } from '@tanstack/react-router';
import { useEffect, useRef } from 'react';

import { Button } from '@/components/ui/button';

import { errorMessage } from '../lib/errors';
import { displayPath } from '../lib/format';
import { savedPpssppPackageOptions, type PpssppPlayClient } from '../lib/library-queries';
import { ppssppPackages } from '../lib/ppsspp-package';

export function PpssppSetup({
  clientId,
  service,
  format,
}: {
  clientId: string;
  service: PpssppPlayClient;
  format: PpssppPackage;
}) {
  const { name, release, saved: savedLabel } = ppssppPackages[format];
  const cache = useQueryClient();
  const heading = useRef<HTMLHeadingElement>(null);
  const focusHeading = useRouterState({
    select: ({ resolvedLocation }) => resolvedLocation?.hash === 'ppsspp-setup',
  });
  const options = savedPpssppPackageOptions(clientId, service);
  const saved = useQuery(options);
  const mutationKey = ['save-ppsspp-package', clientId] as const;
  const saving = useIsMutating({ mutationKey, exact: true }) > 0;
  const save = useMutation({
    mutationKey,
    mutationFn: () => service.chooseAndSavePackage(format),
    networkMode: 'always',
    retry: false,
    onSuccess: async (path) => {
      if (path === null) return;
      await cache.cancelQueries({ queryKey: options.queryKey, exact: true });
      cache.setQueryData(options.queryKey, path);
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
      <p>Choose the official PPSSPP 1.20.4 {release}.</p>
      {format === 'app_image' && (
        <p>Play requires a local X11 session, PulseAudio and Bubblewrap.</p>
      )}
      <div className="emulator-setup-file">
        {saved.data !== undefined && (
          <p className={saved.data ? 'path-text' : undefined}>
            {saved.data ? displayPath(saved.data) : `No ${name} saved`}
          </p>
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
          Choose PPSSPP {name}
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
        Reload saved {name}
      </Button>
      <div className="emulator-setup-status" role="status">
        {saving ? (
          <p>Checking the PPSSPP {name}…</p>
        ) : saved.isPending && saved.isFetching ? (
          <p>Opening saved PPSSPP setup…</p>
        ) : saved.isFetching ? (
          <p>Reloading the saved PPSSPP {name}…</p>
        ) : saved.error ? (
          <p className="recovery-error">
            {saved.data === undefined
              ? `Could not read the saved PPSSPP ${name}. `
              : `Could not reload the saved PPSSPP ${name}. `}
            {errorMessage(saved.error)}
          </p>
        ) : save.data ? (
          <p>{savedLabel}</p>
        ) : null}
        {!saving && save.error && <p className="recovery-error">{errorMessage(save.error)}</p>}
      </div>
    </section>
  );
}
