import type { RetroArchSetupProfile } from '@rabbitden/contracts';
import { useIsMutating, useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useNavigate, useSearch } from '@tanstack/react-router';
import { useId, useState } from 'react';

import { Button } from '@/components/ui/button';
import { NativeSelect } from '@/components/ui/native-select';

import { PpssppSetup } from '../components/PpssppSetup';
import { useApplication } from '../lib/application-context';
import { errorMessage } from '../lib/errors';
import {
  capabilitiesQueryOptions,
  savedRetroArchQueryOptions,
  type RetroArchSetupClient,
  type RetroArchSystem,
} from '../lib/library-queries';

type SetupResult = Awaited<ReturnType<RetroArchSetupClient['check']>>;
type FileSelection = Parameters<RetroArchSetupClient['save']>[0];

const supportedSetup = 'RetroArch setup is available on Windows x64 and for Game Boy on Linux x64.';

const systems = {
  nes_famicom: { label: 'NES and Famicom', core: 'FCEUmm' },
  game_boy: { label: 'Game Boy', core: 'Gambatte' },
} satisfies Record<RetroArchSystem, { label: string; core: string }>;

export function EmulatorSetup() {
  const { client } = useApplication();
  const capabilities = useQuery(capabilitiesQueryOptions(client));
  const { system: requestedSystem = 'nes_famicom' } = useSearch({ from: '/emulators' });
  const profile = capabilities.data?.retroarchSetupProfile;
  const system = profile === 'linux_game_boy' ? 'game_boy' : requestedSystem;
  const navigate = useNavigate({ from: '/emulators' });
  const systemId = useId();

  return (
    <div className="emulator-workspace">
      <header className="page-heading">
        <div>
          <h1 tabIndex={-1}>Emulators</h1>
          <p>Check and save emulator files for this device.</p>
        </div>
      </header>
      {!client.retroArchSetup || capabilities.data?.retroarchSetup === false ? (
        <p>{supportedSetup}</p>
      ) : profile ? (
        <>
          {profile === 'windows_portable' && (
            <div className="emulator-setup-system">
              <label htmlFor={systemId}>System</label>
              <NativeSelect
                id={systemId}
                value={system}
                onChange={(event) =>
                  void navigate({
                    search: event.currentTarget.value === 'game_boy' ? { system: 'game_boy' } : {},
                    replace: true,
                  })
                }
              >
                <option value="nes_famicom">{systems.nes_famicom.label}</option>
                <option value="game_boy">{systems.game_boy.label}</option>
              </NativeSelect>
            </div>
          )}
          <RetroArchForm
            key={system}
            client={client.retroArchSetup}
            system={system}
            profile={profile}
          />
        </>
      ) : capabilities.error ? (
        <p role="status">{errorMessage(capabilities.error)}</p>
      ) : (
        <p>Checking desktop capabilities…</p>
      )}
      {client.ppssppPlay && capabilities.data?.ppssppPackage && (
        <PpssppSetup
          clientId={client.id}
          service={client.ppssppPlay}
          format={capabilities.data.ppssppPackage}
        />
      )}
    </div>
  );
}

function RetroArchForm({
  client,
  system,
  profile,
}: {
  client: RetroArchSetupClient;
  system: RetroArchSystem;
  profile: RetroArchSetupProfile;
}) {
  const { label, core: coreName } = systems[system];
  const files = [
    { kind: 'executable', title: 'Choose RetroArch', empty: 'No program selected' },
    { kind: 'core', title: `Choose ${coreName}`, empty: 'No core selected' },
  ] as const;
  const id = useId();
  const { client: application } = useApplication();
  const queryClient = useQueryClient();
  const mutationKey = ['check-retroarch-setup', application.id] as const;
  const savedOptions = savedRetroArchQueryOptions(application.id, client, system);
  const savedKey = savedOptions.queryKey;
  const working = useIsMutating({ mutationKey }) > 0;
  const [draft, setDraft] = useState<Partial<FileSelection>>();
  const saved = useQuery(savedOptions);
  const busy = saved.isPending || working;
  const selection = draft ?? saved.data;
  const { executable, core } = selection ?? {};
  const savedCheck = useQuery({
    queryKey: ['check-saved-retroarch-files', application.id, system, executable, core],
    queryFn: () => (executable && core ? client.check(executable, core, system) : null),
    enabled: !draft && Boolean(executable && core),
    networkMode: 'always',
    retry: false,
    gcTime: 0,
  });
  const check = useMutation({
    mutationKey,
    networkMode: 'always',
    mutationFn: ({ files, save }: { files: FileSelection; save: boolean }) =>
      save ? client.save(files, system) : client.check(files.executable, files.core, system),
    onSuccess: async (result, { files, save }) => {
      if (!save || result.state !== 'qualified') return;
      await queryClient.cancelQueries({ queryKey: savedKey, exact: true });
      queryClient.setQueryData(savedKey, files);
    },
  });
  const picker = useMutation({
    mutationKey,
    networkMode: 'always',
    mutationFn: (kind: 'executable' | 'core') => client.selectFile(kind, system, profile),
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
        {profile === 'linux_game_boy' ? (
          <p>
            Choose Debian RetroArch 1.20.0 and its verified Gambatte core for Game Boy play in
            RADen.
          </p>
        ) : (
          <p>
            Choose the program from the complete Windows x64 portable release and {coreName} from
            the matching core archive.
          </p>
        )}
        {files.map(({ kind, title, empty }) => (
          <div key={kind} className="emulator-setup-file">
            <p id={`${id}-${kind}`}>{selection?.[kind] ?? empty}</p>
            <Button
              type="button"
              variant="secondary"
              aria-describedby={`${id}-${kind}`}
              disabled={busy}
              focusableWhenDisabled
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
        <Button type="submit" disabled={!hasBothFiles || busy} focusableWhenDisabled={hasBothFiles}>
          {check.isPending && !check.variables.save ? 'Checking setup…' : 'Check setup'}
        </Button>
        <Button
          type="button"
          variant="secondary"
          disabled={!hasBothFiles || busy}
          focusableWhenDisabled={hasBothFiles}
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
          <p>{describeSetup(result, label, coreName)}</p>
        ) : saved.isPending ? (
          <p>Opening saved setup…</p>
        ) : !draft && savedCheck.isFetching ? (
          <p>Checking saved files…</p>
        ) : null}
      </div>
    </form>
  );
}

function describeSetup(result: SetupResult, system: string, core: string): string {
  switch (result.state) {
    case 'qualified':
      return `RetroArch ${result.retroarchVersion} and ${core} match the files qualified for ${system} play.`;
    case 'unsupported_platform':
      return supportedSetup;
    case 'unqualified_build': {
      const release = `RetroArch ${result.retroarchVersion} Windows x64`;
      if (result.executableMatches) return `Choose ${core} from the ${release} core archive.`;
      if (result.coreMatches) return `Choose retroarch.exe from the ${release} portable archive.`;
      return `Choose both files from the ${release} release archives.`;
    }
  }
}
