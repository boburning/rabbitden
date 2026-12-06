import {
  keepPreviousData,
  useIsMutating,
  useMutation,
  useQuery,
  useQueryClient,
} from '@tanstack/react-query';
import { Link } from '@tanstack/react-router';
import { useId, useRef, useState } from 'react';

import { Button } from '@/components/ui/button';
import { NativeSelect } from '@/components/ui/native-select';

import type { ApplicationClient } from '../lib/application-client';
import { errorMessage } from '../lib/errors';
import { displayPath, plural } from '../lib/format';
import { applicationKeys } from '../lib/library-queries';

type TransferClient = NonNullable<ApplicationClient['portable']>;
type ExportSelection = { path: string; choice: number };
type TransferScope = { client: TransferClient; clientId: string; mutationKey: readonly string[] };

export function PortableFolderTransfer({
  client,
  clientId,
}: {
  client: TransferClient;
  clientId: string;
}) {
  const id = useId();
  const mutationKey = ['portable-folder-transfer', id] as const;
  const queryClient = useQueryClient();
  const pending = useIsMutating({ mutationKey }) > 0;
  const [archive, setArchive] = useState<ExportSelection | null>(null);
  const exportFile = useMutation({
    mutationKey,
    networkMode: 'always',
    mutationFn: async () => {
      const path = await client.selectOutput();
      if (!path) return null;
      const result = await client.export(path);
      return { path, rootCount: result.rootCount };
    },
  });
  const picker = useMutation({
    mutationKey,
    networkMode: 'always',
    mutationFn: client.selectArchive,
    onSuccess: (path) => {
      if (path) setArchive((previous) => ({ path, choice: (previous?.choice ?? 0) + 1 }));
    },
  });

  return (
    <details className="recovery-section portable-transfer">
      <summary>Transfer folder records</summary>
      <p className="portable-hint">Exports include folder IDs and relative filenames.</p>
      <div className="workspace-recovery-actions">
        <Button
          variant="secondary"
          disabled={pending}
          focusableWhenDisabled
          onClick={() => {
            if (queryClient.isMutating({ mutationKey })) return;
            picker.reset();
            exportFile.mutate();
          }}
        >
          {exportFile.isPending ? 'Exporting folder records…' : 'Export folder records'}
        </Button>
        <Button
          variant="secondary"
          disabled={pending}
          focusableWhenDisabled
          onClick={() => {
            if (queryClient.isMutating({ mutationKey })) return;
            exportFile.reset();
            picker.mutate();
          }}
        >
          Choose library export
        </Button>
      </div>
      <div className="recovery-feedback" role="status">
        {picker.error || exportFile.error ? (
          <p className="recovery-error">{errorMessage(picker.error ?? exportFile.error)}</p>
        ) : exportFile.data ? (
          <p>
            Exported records for {plural(exportFile.data.rootCount, 'folder')} to{' '}
            <code>{displayPath(exportFile.data.path)}</code>.
          </p>
        ) : null}
      </div>
      {archive && (
        <FolderBinding
          key={archive.choice}
          archive={archive}
          client={client}
          clientId={clientId}
          mutationKey={mutationKey}
        />
      )}
    </details>
  );
}

function FolderBinding({
  archive,
  client,
  clientId,
  mutationKey,
}: TransferScope & { archive: ExportSelection }) {
  const rootLabel = useId();
  const queryClient = useQueryClient();
  const pending = useIsMutating({ mutationKey }) > 0;
  const [after, setAfter] = useState<string | null>(null);
  const [didPage, setDidPage] = useState(false);
  const [rootId, setRootId] = useState('');
  const reviewed = useRef<string | null>(null);
  const folders = useQuery({
    queryKey: [...mutationKey, 'folders', archive.path, archive.choice, after],
    queryFn: async () => {
      const page = await client.readFolders(archive.path, after, reviewed.current);
      reviewed.current = page.fingerprint;
      return page;
    },
    placeholderData: keepPreviousData,
    networkMode: 'always',
    gcTime: 0,
    retry: false,
  });
  const root = folders.isPlaceholderData
    ? undefined
    : folders.data?.roots.find((folder) => folder.id === rootId);
  const paging = pending || folders.isFetching;
  const next = folders.data?.nextAfter;
  const showPage = (next: string | null) => {
    if (folders.isFetching || queryClient.isMutating({ mutationKey })) return;
    if (next !== null) setDidPage(true);
    setRootId('');
    setAfter(next);
  };

  return (
    <fieldset className="recovery-fields portable-binding">
      <legend>Bind a folder</legend>
      <p>
        <code>{displayPath(archive.path)}</code>
      </p>
      {folders.error ? (
        <div className="recovery-field">
          <p className="recovery-error" role="status">
            {errorMessage(folders.error)}
          </p>
          <Button
            variant="secondary"
            disabled={paging}
            focusableWhenDisabled
            onClick={() => void folders.refetch()}
          >
            Retry folder review
          </Button>
        </div>
      ) : folders.data ? (
        folders.data.rootCount === 0 ? (
          <p role="status">This export has no desktop folders.</p>
        ) : (
          <>
            <p className="portable-hint">
              {plural(folders.data.rootCount, 'folder')} in this export.
            </p>
            <div className="recovery-field">
              <label htmlFor={rootLabel}>Folder from export</label>
              <NativeSelect
                id={rootLabel}
                value={rootId}
                aria-disabled={paging}
                onChange={(event) => {
                  if (!folders.isFetching && !queryClient.isMutating({ mutationKey }))
                    setRootId(event.currentTarget.value);
                }}
              >
                <option value="">Choose a saved folder</option>
                {folders.data.roots.map((folder) => (
                  <option key={folder.id} value={folder.id}>
                    {folder.id} · {plural(folder.copyCount, 'saved path')}
                  </option>
                ))}
              </NativeSelect>
            </div>
          </>
        )
      ) : (
        <p>Reading the library export…</p>
      )}
      {(didPage || next) && (
        <div className="recovery-field">
          <Button
            variant="secondary"
            disabled={paging || after === null}
            focusableWhenDisabled
            onClick={() => showPage(null)}
          >
            First folders
          </Button>
          <Button
            variant="secondary"
            disabled={paging || !next}
            focusableWhenDisabled
            onClick={() => {
              if (next) showPage(next);
            }}
          >
            Next folders
          </Button>
        </div>
      )}
      {root && folders.data && (
        <LocalFolder
          key={root.id}
          archive={archive}
          rootId={root.id}
          fingerprint={folders.data.fingerprint}
          client={client}
          clientId={clientId}
          mutationKey={mutationKey}
        />
      )}
    </fieldset>
  );
}

function LocalFolder({
  archive,
  rootId,
  fingerprint,
  client,
  clientId,
  mutationKey,
}: TransferScope & { archive: ExportSelection; rootId: string; fingerprint: string }) {
  const queryClient = useQueryClient();
  const pending = useIsMutating({ mutationKey }) > 0;
  const submitted = useRef(false);
  const [directory, setDirectory] = useState<string | null>(null);
  const [after, setAfter] = useState<string | null>(null);
  const [didPage, setDidPage] = useState(false);
  const copies = useQuery({
    queryKey: [...mutationKey, 'copies', archive.path, archive.choice, rootId, after],
    queryFn: () => client.readCopies(archive.path, rootId, after, fingerprint),
    placeholderData: keepPreviousData,
    networkMode: 'always',
    gcTime: 0,
    retry: false,
  });
  const binding = useMutation({
    mutationKey,
    networkMode: 'always',
    mutationFn: (path: string) => client.bind(archive.path, rootId, path, fingerprint),
    onSuccess: () => queryClient.resetQueries({ queryKey: applicationKeys.library(clientId) }),
    onError: () => {
      submitted.current = false;
    },
  });
  const picker = useMutation({
    mutationKey,
    networkMode: 'always',
    mutationFn: client.selectFolder,
    onSuccess: (path) => {
      if (path) {
        submitted.current = false;
        binding.reset();
        setDirectory(path);
      }
    },
  });
  const busy = pending || copies.isFetching;
  const isBusy = () => copies.isFetching || queryClient.isMutating({ mutationKey }) > 0;
  const next = copies.data?.nextAfter;
  const error = picker.error ?? binding.error ?? copies.error;
  const retryPaths = (
    <Button
      variant="secondary"
      disabled={busy}
      focusableWhenDisabled
      onClick={() => {
        if (!isBusy()) void copies.refetch();
      }}
    >
      Retry saved paths
    </Button>
  );

  return (
    <>
      {didPage || copies.data?.copies.length ? (
        <details className="portable-paths">
          <summary>Review saved paths</summary>
          {copies.error ? (
            retryPaths
          ) : copies.data ? (
            <ul>
              {copies.data.copies.map((copy) => (
                <li key={copy.id}>
                  <code>{copy.relativePath}</code>
                </li>
              ))}
            </ul>
          ) : (
            <p>Reading saved paths…</p>
          )}
          {(didPage || next) && (
            <div className="recovery-field">
              <Button
                variant="secondary"
                disabled={busy || after === null}
                focusableWhenDisabled
                onClick={() => {
                  if (!isBusy() && after !== null) setAfter(null);
                }}
              >
                First paths
              </Button>
              <Button
                variant="secondary"
                disabled={busy || !next}
                focusableWhenDisabled
                onClick={() => {
                  if (!isBusy() && next) {
                    setDidPage(true);
                    setAfter(next);
                  }
                }}
              >
                Next paths
              </Button>
            </div>
          )}
        </details>
      ) : copies.data ? (
        <p>This folder has no saved paths.</p>
      ) : copies.error ? (
        retryPaths
      ) : (
        <p>Reading saved paths…</p>
      )}
      <div className="recovery-field">
        <Button
          variant="secondary"
          disabled={busy || binding.isSuccess}
          focusableWhenDisabled
          onClick={() => {
            if (!isBusy() && !submitted.current) picker.mutate();
          }}
        >
          Choose local folder
        </Button>
        {directory && <code>{displayPath(directory)}</code>}
        <Button
          disabled={!directory || busy || !copies.data || !!copies.error || binding.isSuccess}
          focusableWhenDisabled={!!directory}
          onClick={() => {
            if (!directory || !copies.data || copies.error || isBusy() || submitted.current) return;
            submitted.current = true;
            picker.reset();
            binding.mutate(directory);
          }}
        >
          {binding.isPending ? 'Binding folder…' : 'Bind folder'}
        </Button>
      </div>
      <div className="recovery-feedback" role="status">
        {error ? (
          <p className="recovery-error">{errorMessage(error)}</p>
        ) : binding.data ? (
          <p>
            Bound <code>{displayPath(binding.data.folder)}</code>. Scan the folder in Library to
            check local files.
          </p>
        ) : null}
      </div>
      {binding.data && (
        <div className="recovery-field">
          <Link to="/library" search={{ folder: binding.data.rootId }} className="button secondary">
            Open bound folder
          </Link>
        </div>
      )}
    </>
  );
}
