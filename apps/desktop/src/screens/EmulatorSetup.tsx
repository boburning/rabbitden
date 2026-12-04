import { useIsMutating, useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useId, useState } from 'react';

import { Button } from '@/components/ui/button';

import type { ApplicationClient } from '../lib/application-client';
import { useApplication } from '../lib/application-context';
import { errorMessage } from '../lib/errors';
import { capabilitiesQueryOptions } from '../lib/library-queries';

type SetupClient = NonNullable<ApplicationClient['retroArchSetup']>;
type FileKind = Parameters<SetupClient['selectFile']>[0];
type SetupResult = Awaited<ReturnType<SetupClient['check']>>;

const files = [
  { kind: 'executable', title: 'Choose RetroArch', empty: 'No program selected' },
  { kind: 'core', title: 'Choose FCEUmm', empty: 'No core selected' },
] as const;

export function EmulatorSetup() {
  const { client } = useApplication();
  const capabilities = useQuery(capabilitiesQueryOptions(client));

  return (
    <div className="emulator-workspace">
      <header className="page-heading">
        <div>
          <h1 tabIndex={-1}>Emulators</h1>
          <p>Check the RetroArch setup for temporary NES and Famicom play.</p>
        </div>
      </header>
      {!client.retroArchSetup || capabilities.data?.retroarchSetup === false ? (
        <p>To check your RetroArch files, open RAbbitDen on Windows x64.</p>
      ) : capabilities.data ? (
        <RetroArchForm client={client.retroArchSetup} />
      ) : capabilities.error ? (
        <p role="status">{errorMessage(capabilities.error)}</p>
      ) : (
        <p>Checking desktop capabilities…</p>
      )}
    </div>
  );
}

function RetroArchForm({ client }: { client: SetupClient }) {
  const id = useId();
  const queryClient = useQueryClient();
  const mutationKey = ['check-retroarch-setup', id] as const;
  const busy = useIsMutating({ mutationKey }) > 0;
  const [selection, setSelection] = useState<Partial<Record<FileKind, string>>>({});
  const check = useMutation({
    mutationKey,
    networkMode: 'always',
    mutationFn: ({ executable, core }: Record<FileKind, string>) => client.check(executable, core),
  });
  const picker = useMutation({
    mutationKey,
    networkMode: 'always',
    mutationFn: client.selectFile,
    onSuccess: (path, kind) => {
      if (!path) return;
      setSelection((current) => ({ ...current, [kind]: path }));
      check.reset();
    },
  });
  const { executable, core } = selection;
  const failure = picker.error ?? check.error;

  return (
    <form
      onSubmit={(event) => {
        event.preventDefault();
        if (!executable || !core || queryClient.isMutating({ mutationKey })) return;
        picker.reset();
        check.mutate({ executable, core });
      }}
    >
      <fieldset className="emulator-setup-files">
        <legend>RetroArch setup</legend>
        <p>
          Choose the program from the complete Windows x64 portable extraction and FCEUmm from the
          matching core archive.
        </p>
        {files.map(({ kind, title, empty }) => (
          <div key={kind} className="emulator-setup-file">
            <p id={`${id}-${kind}`}>{selection[kind] ?? empty}</p>
            <Button
              type="button"
              variant="secondary"
              aria-describedby={`${id}-${kind}`}
              aria-disabled={busy}
              onClick={() => {
                if (!queryClient.isMutating({ mutationKey })) picker.mutate(kind);
              }}
            >
              {title}
            </Button>
          </div>
        ))}
      </fieldset>
      <Button
        className="emulator-setup-submit"
        type="submit"
        disabled={!executable || !core}
        aria-disabled={busy}
      >
        {check.isPending ? 'Checking setup…' : 'Check setup'}
      </Button>
      <div className="emulator-setup-status" role="status">
        {failure ? (
          <p className="recovery-error">{errorMessage(failure)}</p>
        ) : check.data ? (
          <p>{describeSetup(check.data)}</p>
        ) : null}
      </div>
    </form>
  );
}

function describeSetup(result: SetupResult): string {
  switch (result.state) {
    case 'qualified':
      return `RetroArch ${result.retroarchVersion} and FCEUmm match the files qualified for temporary play.`;
    case 'unsupported_platform':
      return 'To check your RetroArch files, open RAbbitDen on Windows x64.';
    case 'unqualified_build': {
      const release = `RetroArch ${result.retroarchVersion} Windows x64`;
      if (result.executableMatches) return `Choose FCEUmm from the ${release} core archive.`;
      if (result.coreMatches) return `Choose retroarch.exe from the ${release} portable archive.`;
      return `Choose both files from the ${release} release archives.`;
    }
  }
}
