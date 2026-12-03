import {
  mutationOptions,
  queryOptions,
  useMutation,
  useQuery,
  useQueryClient,
} from '@tanstack/react-query';
import type { QueryClient } from '@tanstack/react-query';
import type { LibraryPageRequest } from '@rabbitden/contracts';
import { useEffect, useMemo } from 'react';
import type { ApplicationClient } from './application-client';
import { ApplicationError } from './errors';
import { emptyOverview } from './library-state';

export const applicationKeys = {
  all: (clientId: string) => ['application', clientId] as const,
  library: (clientId: string) => [...applicationKeys.all(clientId), 'library'] as const,
  libraryPages: (clientId: string) => [...applicationKeys.all(clientId), 'library-pages'] as const,
  libraryReports: (clientId: string) =>
    [...applicationKeys.all(clientId), 'library-reports'] as const,
  scanJobs: (clientId: string) => [...applicationKeys.all(clientId), 'scan-jobs'] as const,
  capabilities: (clientId: string) => [...applicationKeys.all(clientId), 'capabilities'] as const,
};

export const libraryQueryOptions = (client: ApplicationClient) =>
  queryOptions({
    queryKey: applicationKeys.library(client.id),
    queryFn: () => client.readLibraryOverview(),
    networkMode: 'always',
    retry: false,
  });

export const libraryPageQueryOptions = (
  client: ApplicationClient,
  revision: string,
  request: LibraryPageRequest,
) =>
  queryOptions({
    queryKey: [...applicationKeys.libraryPages(client.id), revision, request] as const,
    queryFn: async () => {
      const page = await client.readLibraryPage(request);
      if (page.revision !== revision)
        throw new ApplicationError({
          code: 'library_changed',
          message: 'The library changed. Reload the first page.',
        });
      return page;
    },
    networkMode: 'always',
    retry: false,
    gcTime: 0,
  });

function libraryReportQueryOptions(client: ApplicationClient, revision: string) {
  return queryOptions({
    queryKey: [...applicationKeys.libraryReports(client.id), revision] as const,
    queryFn: () => client.readLibraryReport(revision),
    enabled: revision !== '0',
    networkMode: 'always',
    retry: false,
    gcTime: 0,
  });
}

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
    mutationKey: scanMutationKey(client),
    mutationFn: (rootPath: string) => client.scanFolder(rootPath),
    networkMode: 'always',
    // A failed command may have persisted scan evidence.
    onSettled: () => refreshScanEvidence(queryClient, client),
    retry: false,
  });

const scanMutationKey = (client: ApplicationClient) => [...applicationKeys.all(client.id), 'scan'];

async function refreshScanEvidence(queryClient: QueryClient, client: ApplicationClient) {
  await Promise.all([
    queryClient.invalidateQueries({ queryKey: applicationKeys.library(client.id) }),
    queryClient.invalidateQueries({ queryKey: applicationKeys.scanJobs(client.id) }),
  ]);
}

function useScanUpdates(client: ApplicationClient, queryClient: QueryClient) {
  useEffect(() => {
    if (client.environment === 'preview') return;
    let disposed = false;
    let stop: (() => void) | undefined;
    const refreshJobs = () =>
      queryClient.invalidateQueries({ queryKey: applicationKeys.scanJobs(client.id) });
    void client
      .watchScanUpdates((update) => {
        if (disposed) return;
        if (
          (update === null || update.state === 'completed') &&
          queryClient.isMutating({ mutationKey: scanMutationKey(client) }) === 0
        ) {
          void refreshScanEvidence(queryClient, client);
        } else {
          void refreshJobs();
        }
      })
      .then(
        (unsubscribe) => {
          if (disposed) unsubscribe();
          else {
            stop = unsubscribe;
            void refreshJobs();
          }
        },
        () => {
          // The scan list still refreshes on focus and while an attempt is running.
        },
      );
    return () => {
      disposed = true;
      stop?.();
    };
  }, [client, queryClient]);
}

function operationError(error: Error | null) {
  return error instanceof ApplicationError && error.code === 'scan_cancelled' ? null : error;
}

/** Query owns application data; UI components do not keep parallel snapshot copies. */
export function useLibraryData(client: ApplicationClient) {
  const queryClient = useQueryClient();
  const library = useQuery(libraryQueryOptions(client));
  const overview = library.data ?? emptyOverview;
  const report = useQuery(libraryReportQueryOptions(client, overview.revision));
  const capabilities = useQuery(capabilitiesQueryOptions(client));
  const picker = useMutation(selectFolderMutationOptions(client));
  const scan = useMutation(scanMutationOptions(client, queryClient));
  const retry = useMutation({
    mutationKey: scanMutationKey(client),
    mutationFn: (jobId: string) => client.retryScan(jobId),
    networkMode: 'always',
    onSettled: () => refreshScanEvidence(queryClient, client),
    retry: false,
  });
  const cancel = useMutation({
    mutationKey: [...applicationKeys.all(client.id), 'cancel-scan'],
    mutationFn: (jobId: string) => client.cancelScan(jobId),
    networkMode: 'always',
    onSettled: () =>
      queryClient.invalidateQueries({ queryKey: applicationKeys.scanJobs(client.id) }),
    retry: false,
  });
  const jobs = useQuery({
    queryKey: applicationKeys.scanJobs(client.id),
    queryFn: () => client.readScanJobs(),
    enabled: client.environment !== 'preview',
    networkMode: 'always',
    retry: false,
    refetchInterval: ({ state }) =>
      scan.isPending || retry.isPending || state.data?.[0]?.state === 'running' ? 1000 : false,
  });
  useScanUpdates(client, queryClient);
  const latestScan = jobs.data?.[0];
  const activeScan = latestScan?.state === 'running' ? latestScan : undefined;
  const completedAt = jobs.data?.find((job) => job.state === 'completed')?.updatedAt;
  const shownScanAt = overview.lastScanAt;
  const hasInventory = library.data !== undefined;
  const writingScan = scan.isPending || retry.isPending;
  useEffect(() => {
    if (hasInventory && completedAt && completedAt !== shownScanAt && !writingScan) {
      void queryClient.invalidateQueries({ queryKey: applicationKeys.library(client.id) });
    }
  }, [client.id, completedAt, hasInventory, queryClient, shownScanAt, writingScan]);
  const busy =
    scan.isPending || picker.isPending || retry.isPending || cancel.isPending || !!activeScan;
  const rootIndex = useMemo(
    () => new Map(overview.roots.map(({ root }) => [root.id, root])),
    [overview.roots],
  );

  async function reload() {
    if (busy) return;
    scan.reset();
    picker.reset();
    retry.reset();
    cancel.reset();
    await Promise.all([
      refreshScanEvidence(queryClient, client),
      queryClient.invalidateQueries({
        queryKey: applicationKeys.libraryPages(client.id),
        type: 'active',
      }),
      queryClient.invalidateQueries({
        queryKey: applicationKeys.libraryReports(client.id),
        type: 'active',
      }),
      queryClient.invalidateQueries({ queryKey: applicationKeys.capabilities(client.id) }),
    ]);
  }

  return {
    library,
    overview,
    rootIndex,
    lastReport: report.data ?? null,
    picker,
    scan,
    cancel,
    retry,
    latestScan,
    activeScan,
    reload,
    reloadRead: () => refreshScanEvidence(queryClient, client),
    canScan: client.environment !== 'preview' && capabilities.data?.localInventory === true,
    loading: library.isPending,
    refreshing:
      library.isFetching || report.isFetching || capabilities.isFetching || jobs.isFetching,
    busy,
    busyRoot:
      activeScan?.rootPath ??
      (scan.isPending ? scan.variables : undefined) ??
      (retry.isPending ? latestScan?.rootPath : undefined) ??
      null,
    // The library view owns read failures and retained-data warnings separately from actions.
    error:
      operationError(scan.error) ??
      operationError(retry.error) ??
      cancel.error ??
      picker.error ??
      capabilities.error ??
      (hasInventory && !jobs.isFetching ? jobs.error : null) ??
      report.error,
  };
}
