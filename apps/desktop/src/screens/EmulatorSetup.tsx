import { useIsMutating, useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useId, useState } from 'react';

import { Button } from '@/components/ui/button';

import type { ApplicationClient } from '../lib/application-client';
import { useApplication } from '../lib/application-context';
import { errorMessage } from '../lib/errors';
import { capabilitiesQueryOptions } from '../lib/library-queries';

type SetupClient = NonNullable<ApplicationClient['retroArchSetup']>;
type SetupResult = Awaited<ReturnType<SetupClient['check']>>;
type FileSelection = Parameters<SetupClient['save']>[0];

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
  const { client: application } = useApplication();
  const queryClient = useQueryClient();
  const mutationKey = ['check-retroarch-setup', id] as const;
  const savedKey = ['saved-retroarch-files', application.id] as const;
  const working = useIsMutating({ mutationKey }) > 0;
  const [draft, setDraft] = useState<Partial<FileSelection>>();
  const saved = useQuery({
    queryKey: savedKey,
    queryFn: client.readSaved,
    networkMode: 'always',
    retry: false,
  });
  const busy = saved.isPending || working;
  const selection = draft ?? saved.data;
  const { executable, core } = selection ?? {};
  const savedCheck = useQuery({
    queryKey: ['check-saved-retroarch-files', application.id, executable, core],
    queryFn: () => (executable && core ? client.check(executable, core) : null),
    enabled: !draft && Boolean(executable && core),
    networkMode: 'always',
    retry: false,
    gcTime: 0,
  });
  const check = useMutation({
    mutationKey,
    networkMode: 'always',
    mutationFn: ({ files, save }: { files: FileSelection; save: boolean }) =>
      save ? client.save(files) : client.check(files.executable, files.core),
    onSuccess: async (result, { files, save }) => {
      if (!save || result.state !== 'qualified') return;
      await queryClient.cancelQueries({ queryKey: savedKey, exact: true });
      queryClient.setQueryData(savedKey, files);
    },
  });
  const picker = useMutation({
    mutationKey,
    networkMode: 'always',
    mutationFn: client.selectFile,
    onSuccess: (path, kind) => {
      if (!path) return;
      setDraft((current) => ({ ...(current ?? saved.data), [kind]: path }));
      check.reset();
    },
  });
  const result = check.data ?? (!draft && !check.isPending ? savedCheck.data : null);
  const failure =
    picker.error ??
    check.error ??
    (!draft && !check.data && !check.isPending ? (savedCheck.error ?? saved.error) : null);
  const hasBothFiles = Boolean(executable && core);

  function checkFiles(save: boolean) {
    if (!executable || !core || queryClient.isMutating({ mutationKey })) return;
    picker.reset();
    check.mutate({ files: { executable, core }, save });
  }

  return (
    <form
      onSubmit={(event) => {
        event.preventDefault();
        checkFiles(false);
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
            <p id={`${id}-${kind}`}>{selection?.[kind] ?? empty}</p>
            <Button
              type="button"
              variant="secondary"
              aria-describedby={`${id}-${kind}`}
              aria-disabled={busy}
              onClick={() => {
                if (!saved.isPending && !queryClient.isMutating({ mutationKey }))
                  picker.mutate(kind);
              }}
            >
              {title}
            </Button>
          </div>
        ))}
      </fieldset>
      <div className="emulator-setup-actions">
        <Button type="submit" disabled={!hasBothFiles} aria-disabled={busy}>
          {check.isPending && !check.variables.save ? 'Checking setup…' : 'Check setup'}
        </Button>
        <Button
          type="button"
          variant="secondary"
          disabled={!hasBothFiles}
          aria-disabled={busy}
          onClick={() => checkFiles(true)}
        >
          {check.isPending && check.variables.save ? 'Saving setup…' : 'Save setup'}
        </Button>
      </div>
      <div className="emulator-setup-status" role="status">
        {failure ? (
          <p className="recovery-error">{errorMessage(failure)}</p>
        ) : result?.state === 'qualified' && check.variables?.save ? (
          <p>RetroArch setup saved on this device.</p>
        ) : result ? (
          <p>{describeSetup(result)}</p>
        ) : saved.isPending ? (
          <p>Opening saved setup…</p>
        ) : !draft && savedCheck.isFetching ? (
          <p>Checking saved files…</p>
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
