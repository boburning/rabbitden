import type { RetroArchSetupProfile } from '@rabbitden/contracts';
import { useIsMutating, useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { Link, useNavigate, useSearch } from '@tanstack/react-router';
import { useId, useState } from 'react';

import { Button } from '@/components/ui/button';
import { NativeSelect } from '@/components/ui/native-select';

import { PpssppSetup } from '../components/PpssppSetup';
import { useApplication } from '../lib/application-context';
import { errorMessage } from '../lib/errors';
import { displayPath, formatDate } from '../lib/format';
import {
  capabilitiesQueryOptions,
  savedRetroArchQueryOptions,
  type RetroArchSetupClient,
  type RetroArchSetupSystem,
} from '../lib/library-queries';

type SetupResult = Awaited<ReturnType<RetroArchSetupClient['check']>>['result'];
type FileSelection = Parameters<RetroArchSetupClient['save']>[0];

const supportedSetup = 'RetroArch setup is available on Windows and Linux x64.';

const systems = {
  nes_famicom: { label: 'NES and Famicom', core: 'FCEUmm' },
  game_boy: { label: 'Game Boy', core: 'Gambatte' },
  super_nintendo: { label: 'Super Nintendo', core: 'Snes9x' },
  game_boy_advance: { label: 'Game Boy Advance', core: 'mGBA' },
} satisfies Record<RetroArchSetupSystem, { label: string; core: string }>;

export function EmulatorSetup() {
  const { client, data } = useApplication();
  const capabilities = useQuery(capabilitiesQueryOptions(client));
  const { system: requestedSystem } = useSearch({ from: '/emulators' });
  const superNintendo = capabilities.data?.retroarchSuperNintendoTemporaryPlay === true;
  const gameBoyAdvance = capabilities.data?.retroarchGameBoyAdvanceTemporaryPlay === true;
  const system =
    (requestedSystem === 'super_nintendo' && !superNintendo) ||
    (requestedSystem === 'game_boy_advance' && !gameBoyAdvance)
      ? 'nes_famicom'
      : (requestedSystem ?? 'nes_famicom');
  const profile = capabilities.data?.retroarchSetupProfile;
  const navigate = useNavigate({ from: '/emulators' });
  const systemId = useId();

  return (
    <div className="emulator-workspace">
      <header className="page-heading">
        <div>
          <h1 tabIndex={-1}>Emulators</h1>
          <p>Check and save emulator files for this device.</p>
        </div>
        {!data.androidLibrary && (client.environment !== 'native' || data.canScan) && (
          <Link className="text-button" to="/guides" search={{ guide: 'emulator-support' }}>
            Official emulator support
          </Link>
        )}
      </header>
      {!client.retroArchSetup || capabilities.data?.retroarchSetup === false ? (
        <p>{supportedSetup}</p>
      ) : profile ? (
        <>
          <div className="emulator-setup-system">
            <label htmlFor={systemId}>System</label>
            <NativeSelect
              id={systemId}
              value={system}
              onChange={(event) => {
                const selected = event.currentTarget.value;
                void navigate({
                  search:
                    selected === 'game_boy' ||
                    selected === 'super_nintendo' ||
                    selected === 'game_boy_advance'
                      ? { system: selected }
                      : {},
                  replace: true,
                });
              }}
            >
              <option value="nes_famicom">{systems.nes_famicom.label}</option>
              <option value="game_boy">{systems.game_boy.label}</option>
              {superNintendo && (
                <option value="super_nintendo">{systems.super_nintendo.label}</option>
              )}
              {gameBoyAdvance && (
                <option value="game_boy_advance">{systems.game_boy_advance.label}</option>
              )}
            </NativeSelect>
          </div>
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
  system: RetroArchSetupSystem;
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
  const check = useMutation({
    mutationKey,
    networkMode: 'always',
    mutationFn: ({ files, save }: { files: FileSelection; save: boolean }) =>
      save ? client.save(files, system) : client.check(files.executable, files.core, system),
    onSuccess: async (observation, { files, save }) => {
      if (!save || observation.result.state !== 'qualified') return;
      await queryClient.cancelQueries({ queryKey: savedKey, exact: true });
      queryClient.setQueryData(savedKey, () => ({ ...files, lastCheck: observation }));
      setDraft(undefined);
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
  const checkedSelection =
    check.variables?.files.executable === executable && check.variables?.files.core === core;
  const latest = checkedSelection ? check.data : undefined;
  const observed = latest ?? (draft ? undefined : saved.data?.lastCheck);
  const failure =
    picker.error ??
    (checkedSelection ? check.error : null) ??
    (!draft && !latest ? saved.error : null);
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
        {profile === 'linux_x11' ? (
          <p>
            Choose Debian RetroArch 1.20.0 and{' '}
            {system === 'game_boy'
              ? 'the verified Debian Gambatte core.'
              : `${coreName} from the official Libretro 1.20.0 Linux x64 core archive.`}
          </p>
        ) : (
          <p>
            Choose the program from the complete Windows x64 portable release and {coreName} from
            the matching core archive.
          </p>
        )}
        {files.map(({ kind, title, empty }) => (
          <div key={kind} className="emulator-setup-file">
            <p id={`${id}-${kind}`}>{selection?.[kind] ? displayPath(selection[kind]) : empty}</p>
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
        ) : saved.isPending ? (
          <p>Opening saved setup…</p>
        ) : observed ? (
          <>
            {latest?.result.state === 'qualified' && check.variables?.save && (
              <p>RetroArch setup saved on this device.</p>
            )}
            <p className={observed.result.state === 'rejected' ? 'recovery-error' : undefined}>
              {describeSetup(observed.result, label, coreName)}
            </p>
            {observed.observedAt && (
              <p>
                {latest ? 'Files checked ' : 'Saved files checked '}
                <time dateTime={observed.observedAt}>
                  {formatDate(observed.observedAt, 'medium')}
                </time>
                .
              </p>
            )}
          </>
        ) : hasBothFiles && !check.isPending ? (
          <p>Check setup to review these files.</p>
        ) : null}
      </div>
    </form>
  );
}

function describeSetup(result: SetupResult, system: string, core: string): string {
  switch (result.state) {
    case 'qualified':
      return `RetroArch ${result.retroarchVersion} and ${core} passed the ${system} file check.`;
    case 'rejected':
      return result.reason;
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
