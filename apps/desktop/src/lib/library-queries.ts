import {
  mutationOptions,
  queryOptions,
  useMutation,
  useQuery,
  useQueryClient,
} from '@tanstack/react-query';
import type { QueryClient } from '@tanstack/react-query';
import { useMemo } from 'react';
import type { ApplicationClient } from './application-client';
import { emptyLibrary } from './library-state';

export const applicationKeys = {
  all: (clientId: string) => ['application', clientId] as const,
  library: (clientId: string) => [...applicationKeys.all(clientId), 'library'] as const,
  capabilities: (clientId: string) => [...applicationKeys.all(clientId), 'capabilities'] as const,
};

export const libraryQueryOptions = (client: ApplicationClient) =>
  queryOptions({
    queryKey: applicationKeys.library(client.id),
    queryFn: () => client.readLibrary(),
    networkMode: 'always',
    retry: false,
  });

export const capabilitiesQueryOptions = (client: ApplicationClient) =>
  queryOptions({
    queryKey: applicationKeys.capabilities(client.id),
    queryFn: () => client.readCapabilities(),
    networkMode: 'always',
    retry: false,
  });

export const selectFolderMutationOptions = (client: ApplicationClient) =>
  mutationOptions({
    mutationKey: [...applicationKeys.all(client.id), 'select-folder'],
    mutationFn: () => client.selectFolder(),
    networkMode: 'always',
    retry: false,
  });

export const scanMutationOptions = (client: ApplicationClient, queryClient: QueryClient) =>
  mutationOptions({
    mutationKey: [...applicationKeys.all(client.id), 'scan'],
    mutationFn: (rootPath: string) => client.scanFolder(rootPath),
    networkMode: 'always',
    // A failed command may have persisted scan evidence; always read the authoritative snapshot.
    onSettled: async () => {
      await queryClient.invalidateQueries({ queryKey: applicationKeys.library(client.id) });
    },
    retry: false,
  });

/** Query owns application data; UI components do not keep parallel snapshot copies. */
export function useLibraryData(client: ApplicationClient) {
  const queryClient = useQueryClient();
  const library = useQuery(libraryQueryOptions(client));
  const capabilities = useQuery(capabilitiesQueryOptions(client));
  const picker = useMutation(selectFolderMutationOptions(client));
  const scan = useMutation(scanMutationOptions(client, queryClient));
  const snapshot = library.data ?? emptyLibrary;
  const indexes = useMemo(() => {
    const roots = new Map(snapshot.roots.map((root) => [root.id, root]));
    const rootCounts = new Map<string, number>();
    for (const entry of snapshot.entries)
      rootCounts.set(entry.rootId, (rootCounts.get(entry.rootId) ?? 0) + 1);
    return { roots, rootCounts };
  }, [snapshot]);

  async function reload() {
    if (scan.isPending || picker.isPending) return;
    scan.reset();
    picker.reset();
    await Promise.all([
      queryClient.invalidateQueries({ queryKey: applicationKeys.library(client.id) }),
      queryClient.invalidateQueries({ queryKey: applicationKeys.capabilities(client.id) }),
    ]);
  }

  return {
    snapshot,
    indexes,
    library,
    capabilities,
    picker,
    scan,
    reload,
    canScan: client.environment !== 'preview' && capabilities.data?.localInventory === true,
    loading: library.isPending || capabilities.isPending,
    busy: scan.isPending || picker.isPending,
    busyRoot: scan.isPending ? (scan.variables ?? null) : null,
    error: scan.error ?? picker.error ?? library.error ?? capabilities.error,
  };
}
