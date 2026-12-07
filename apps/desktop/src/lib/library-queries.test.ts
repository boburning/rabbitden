import type { LibraryOverview } from '@rabbitden/contracts';
import {
  environmentManager,
  MutationObserver,
  onlineManager,
  QueryClient,
  QueryObserver,
} from '@tanstack/react-query';
import { afterEach, describe, expect, it, vi } from 'vite-plus/test';

import {
  createLibraryScenario,
  createPagedLibraryScenario,
  fixtureScanReport,
} from '../scenarios/library-scenarios';
import { createFixtureClient } from './application-client';
import { ApplicationError } from './errors';
import { fixtureLibraryReads } from './fixture-library';
import {
  NES_FAMICOM_SYSTEM_ID,
  applicationKeys,
  capabilitiesQueryOptions,
  libraryOverviewQueryOptions,
  libraryPageQueryOptions,
  refreshPreparedCopyHistory,
  retroAchievementsCheckMutationOptions,
  scanIssueQueryOptions,
  scanMutationOptions,
  selectFolderMutationOptions,
} from './library-queries';
import { libraryPageRequest } from './library-search';
import { sampleLibrary } from './samples';

const originalServerEnvironment = environmentManager.isServer();
afterEach(() => {
  onlineManager.setOnline(true);
  environmentManager.setIsServer(() => originalServerEnvironment);
  vi.useRealTimers();
});

describe('query recovery policy', () => {
  it('does not retry failed local reads or wait for a network connection', async () => {
    vi.useFakeTimers();
    environmentManager.setIsServer(() => false);
    onlineManager.setOnline(false);
    const client = {
      ...createLibraryScenario('offline'),
      readLibraryOverview: vi.fn(async () => {
        throw new Error('Local database unavailable.');
      }),
      readCapabilities: vi.fn(async () => {
        throw new Error('Native capabilities unavailable.');
      }),
      readLibraryPage: vi.fn(async () => {
        throw new Error('Local page unavailable.');
      }),
      readScanIssues: vi.fn(async () => {
        throw new Error('Local issues unavailable.');
      }),
    };
    const cache = new QueryClient();
    const observers = [
      new QueryObserver(cache, libraryOverviewQueryOptions(client)),
      new QueryObserver(cache, capabilitiesQueryOptions(client)),
      new QueryObserver(
        cache,
        libraryPageQueryOptions(client, libraryPageRequest({}), 'revision-1'),
      ),
      new QueryObserver(
        cache,
        scanIssueQueryOptions(client, { jobId: 'scan', pageSize: 25, cursor: null }),
      ),
    ];
    const unsubscribe = observers.map((observer) => observer.subscribe(() => undefined));
    try {
      await vi.advanceTimersByTimeAsync(10_000);
      expect(client.readLibraryOverview).toHaveBeenCalledTimes(1);
      expect(client.readCapabilities).toHaveBeenCalledTimes(1);
      expect(client.readLibraryPage).toHaveBeenCalledTimes(1);
      expect(client.readScanIssues).toHaveBeenCalledTimes(1);
      for (const observer of observers) {
        expect(observer.getCurrentResult().status).toBe('error');
        expect(observer.shouldFetchOnReconnect()).toBe(false);
      }
    } finally {
      for (const stop of unsubscribe) stop();
      cache.clear();
    }
  });
});

describe('bounded inventory reads', () => {
  it('refreshes the first open history page when a preparation finishes during its read', async () => {
    const cache = new QueryClient();
    let finishOldPage: (() => void) | undefined;
    const oldPage = new Promise<string[]>((resolve) => {
      finishOldPage = () => resolve([]);
    });
    const list = vi.fn(async () => ['prepared-version']).mockReturnValueOnce(oldPage);
    const history = new QueryObserver(cache, {
      queryKey: [...applicationKeys.preparedCopyHistory('native', 'original'), null],
      queryFn: list,
    });
    const stop = history.subscribe(() => undefined);
    try {
      expect(list).toHaveBeenCalledOnce();
      const refresh = refreshPreparedCopyHistory(cache, 'native', 'original');
      finishOldPage?.();
      await refresh;
      expect(history.getCurrentResult().data).toEqual(['prepared-version']);
    } finally {
      stop();
      cache.clear();
    }
  });

  it('rejects a page from another revision and recovers with a matching overview', async () => {
    const client = createPagedLibraryScenario();
    const cache = new QueryClient();
    const request = libraryPageRequest({});
    const overview = await client.readLibraryOverview();
    try {
      client.publishRevision();
      await expect(
        cache.fetchQuery(libraryPageQueryOptions(client, request, overview.revision)),
      ).rejects.toMatchObject({ code: 'library_changed' });
      expect(
        cache.getQueryData(applicationKeys.page(client.id, request, overview.revision)),
      ).toBeUndefined();
      const current = await client.readLibraryOverview();
      const page = await cache.fetchQuery(
        libraryPageQueryOptions(client, request, current.revision),
      );
      expect(page.revision).toBe(current.revision);
      expect(current.counts.files).toBe(124);
      expect(page.entries).toHaveLength(50);
    } finally {
      cache.clear();
    }
  });

  it('evicts visited pages and never reuses rows across a changed scope', async () => {
    vi.useFakeTimers();
    environmentManager.setIsServer(() => false);
    const client = createPagedLibraryScenario();
    const cache = new QueryClient();
    const request = libraryPageRequest({});
    const overview = await client.readLibraryOverview();
    const page = new QueryObserver(
      cache,
      libraryPageQueryOptions(client, request, overview.revision),
    );
    const stopPage = page.subscribe(() => undefined);
    const jobId = overview.lastScan?.jobId;
    if (!jobId) throw new Error('The fixture needs a scan.');
    const issues = new QueryObserver(
      cache,
      scanIssueQueryOptions(client, { jobId, pageSize: 25, cursor: null }),
    );
    const stopIssues = issues.subscribe(() => undefined);
    try {
      const first = (await page.refetch()).data;
      expect(first?.entries).toHaveLength(50);
      expect(overview.counts.files).toBe(123);
      expect(overview).not.toHaveProperty('entries');
      expect(overview.lastScan).not.toHaveProperty('issues');
      if (!first?.nextCursor) throw new Error('The fixture must have another file page.');
      page.setOptions(
        libraryPageQueryOptions(
          client,
          { ...request, cursor: first.nextCursor },
          overview.revision,
        ),
      );
      expect(page.getCurrentResult().data).toBeUndefined();
      const second = (await page.refetch()).data;
      expect(second?.entries).toHaveLength(50);
      expect(second?.entries[0]?.fileName).toBe('Synthetic file 051.bin');
      page.setOptions(
        libraryPageQueryOptions(
          client,
          libraryPageRequest({ folder: 'console', availability: 'missing', q: '123' }),
          overview.revision,
        ),
      );
      expect(page.getCurrentResult().data).toBeUndefined();
      expect((await page.refetch()).data?.entries).toEqual([]);

      const firstIssues = (await issues.refetch()).data;
      expect(firstIssues?.issues).toHaveLength(25);
      if (!firstIssues?.nextCursor) throw new Error('The fixture must have another issue page.');
      issues.setOptions(
        scanIssueQueryOptions(client, { jobId, pageSize: 25, cursor: firstIssues.nextCursor }),
      );
      expect(issues.getCurrentResult().data).toBeUndefined();
      expect((await issues.refetch()).data?.issues).toHaveLength(25);
      await vi.advanceTimersByTimeAsync(1);
      expect(
        cache
          .getQueryCache()
          .findAll({ queryKey: [...applicationKeys.library(client.id), 'page'] }),
      ).toHaveLength(1);
      expect(
        cache
          .getQueryCache()
          .findAll({ queryKey: [...applicationKeys.all(client.id), 'scan-issues'] }),
      ).toHaveLength(1);
      stopPage();
      stopIssues();
      await vi.advanceTimersByTimeAsync(1);
      expect(cache.getQueryCache().getAll()).toHaveLength(0);
    } finally {
      stopPage();
      stopIssues();
      cache.clear();
    }
  });
});

describe('local application operations', () => {
  it.each([false, true])(
    'refreshes the inventory revision after an identity publication (different SHA: %s)',
    async (differentSha) => {
      const client = createPagedLibraryScenario({ raChecks: true });
      const service = client.retroAchievements;
      const cache = new QueryClient();
      const overview = new QueryObserver(cache, libraryOverviewQueryOptions(client));
      const unsubscribe = overview.subscribe(() => undefined);
      try {
        const before = await cache.fetchQuery(libraryOverviewQueryOptions(client));
        const request = libraryPageRequest({});
        const first = await client.readLibraryPage(request);
        const copy = first.entries.find((entry) => entry.availability === 'present');
        if (!service || !copy) throw new Error('The fixture needs a checkable copy.');
        const check = new MutationObserver(
          cache,
          retroAchievementsCheckMutationOptions(
            {
              clientId: client.id,
              service,
              copyId: copy.id,
              systemId: NES_FAMICOM_SYSTEM_ID,
              sha256: differentSha ? 'f'.repeat(64) : copy.sha256,
              available: true,
            },
            cache,
          ),
        );
        await check.mutate();
        const current = cache.getQueryData<LibraryOverview>(applicationKeys.overview(client.id));
        if (!current) throw new Error('The published inventory must remain available.');
        expect(current.revision).not.toBe(before.revision);
        expect(current.lastScan).toEqual(before.lastScan);
        const page = await cache.fetchQuery(
          libraryPageQueryOptions(client, request, current.revision),
        );
        expect(page.entries).toHaveLength(50);
        if (!page.nextCursor) throw new Error('The fixture needs a second page.');
        const next = await cache.fetchQuery(
          libraryPageQueryOptions(
            client,
            { ...request, cursor: page.nextCursor },
            current.revision,
          ),
        );
        expect(next.entries[0]?.fileName).toBe('Synthetic file 051.bin');
      } finally {
        unsubscribe();
        cache.clear();
      }
    },
  );

  it.each(['Game copy lookup', 'saved copy check'] as const)(
    'discards a %s read that started before the scan published',
    async (read) => {
      const client = createLibraryScenario('offline');
      const cache = new QueryClient();
      let finishRetiredRead = () => {};
      const retiredRead = new Promise<string[]>((resolve) => {
        finishRetiredRead = () => resolve(['removed-copy']);
      });
      const readCopyEvidence = vi
        .fn<() => Promise<string[]>>()
        .mockReturnValueOnce(retiredRead)
        .mockResolvedValue([]);
      const queryKey =
        read === 'Game copy lookup'
          ? [...applicationKeys.raGamePlayTargets(client.id), 6070]
          : [...applicationKeys.raCopyChecks(client.id), 'removed-copy', 7, 'f'.repeat(64), true];
      const evidence = new QueryObserver(cache, { queryKey, queryFn: readCopyEvidence });
      const stop = evidence.subscribe(() => undefined);
      const scan = new MutationObserver(cache, scanMutationOptions(client, cache));

      try {
        const root = await client.selectFolder();
        if (!root) throw new Error('The fixture must supply its synthetic folder.');
        const publishing = scan.mutate({ kind: 'path', rootPath: root });
        try {
          await vi.waitFor(() => expect(readCopyEvidence).toHaveBeenCalledTimes(2));
        } finally {
          finishRetiredRead();
          await publishing;
        }
        expect(evidence.getCurrentResult().data).toEqual([]);
      } finally {
        stop();
        cache.clear();
      }
    },
  );

  it('refreshes a stale folder before reopening the native picker', async () => {
    const snapshot = sampleLibrary();
    const oldRoot = snapshot.roots[0];
    if (!oldRoot) throw new Error('The fixture must supply a folder.');
    const moved = { ...oldRoot, path: '/example/New location' };
    const chosen = '/example/Replacement folder';
    const refusal = new ApplicationError({
      code: 'root_binding_changed',
      message: 'The saved folder location changed.',
    });
    const selectFolder = vi.fn(async () => chosen);
    const review = {
      rootId: moved.id,
      path: moved.path,
      completedRebind: '2',
      workspaceGeneration: '0',
    };
    const client = {
      ...createLibraryScenario('offline'),
      ...fixtureLibraryReads(snapshot, []),
      selectFolder,
      rebindRoot: {
        review: async (rootId: string, path: string) => {
          if (rootId !== moved.id || path !== moved.path) throw refusal;
          return review;
        },
        apply: async () => fixtureScanReport(snapshot),
      },
    };
    const cache = new QueryClient();
    const options = libraryOverviewQueryOptions(client);
    const observer = new QueryObserver(cache, options);
    const stop = observer.subscribe(() => undefined);
    try {
      const shown = (await cache.fetchQuery(options)).roots[0]?.root;
      expect(shown).toEqual(oldRoot);
      snapshot.roots[0] = moved;
      const picker = new MutationObserver(cache, selectFolderMutationOptions(client, cache));
      await expect(picker.mutate(shown)).rejects.toBe(refusal);
      expect(selectFolder).not.toHaveBeenCalled();
      const current = observer.getCurrentResult().data?.roots[0]?.root;
      expect(current).toEqual(moved);
      await expect(picker.mutate(current)).resolves.toEqual({
        kind: 'rebind',
        review,
        rootPath: chosen,
      });
      expect(selectFolder).toHaveBeenCalledOnce();
    } finally {
      stop();
      cache.clear();
    }
  });

  it('completes offline operations and refreshes data before success callbacks', async () => {
    onlineManager.setOnline(false);
    const client = createLibraryScenario('offline');
    const cache = new QueryClient();
    const observer = new QueryObserver(cache, libraryOverviewQueryOptions(client));
    const unsubscribe = observer.subscribe(() => undefined);
    const scanner = new MutationObserver(cache, scanMutationOptions(client, cache));
    const unsubscribeScanner = scanner.subscribe(() => undefined);
    const onScanSuccess = vi.fn(() =>
      cache.getQueryData<LibraryOverview>(applicationKeys.overview(client.id)),
    );
    try {
      const snapshot = await cache.fetchQuery(libraryOverviewQueryOptions(client));
      expect(snapshot.counts.files).toBe(6);
      expect(await cache.fetchQuery(capabilitiesQueryOptions(client))).toHaveProperty(
        'localInventory',
        true,
      );
      const picker = new MutationObserver(cache, selectFolderMutationOptions(client, cache));
      const request = await picker.mutate();
      if (!request) throw new Error('The fixture must supply its synthetic folder.');
      const report = await scanner.mutate(request, { onSuccess: onScanSuccess });
      expect(report.complete).toBe(true);
      expect(onScanSuccess).toHaveReturnedWith(expect.objectContaining({ lastScan: report }));
    } finally {
      unsubscribe();
      unsubscribeScanner();
      cache.clear();
    }
  });

  it('refreshes retained scan evidence even when a scan command rejects', async () => {
    const snapshot = sampleLibrary();
    const partial = fixtureScanReport(snapshot, false);
    const client = {
      ...createLibraryScenario('partial'),
      ...createFixtureClient('retained-evidence', snapshot),
      scanFolder: async () => {
        snapshot.lastScan = partial;
        throw new Error('Scan interrupted after evidence was saved.');
      },
    };
    const cache = new QueryClient();
    const observer = new QueryObserver(cache, libraryOverviewQueryOptions(client));
    const unsubscribe = observer.subscribe(() => undefined);
    try {
      await cache.fetchQuery(libraryOverviewQueryOptions(client));
      const scanner = new MutationObserver(cache, scanMutationOptions(client, cache));
      await expect(scanner.mutate({ kind: 'path', rootPath: partial.rootPath })).rejects.toThrow(
        'Scan interrupted after evidence was saved.',
      );
      expect(cache.getQueryData(applicationKeys.overview(client.id))).toEqual(
        await client.readLibraryOverview(),
      );
      expect(snapshot.entries).toHaveLength(6);
      expect(snapshot.lastScan?.complete).toBe(false);
    } finally {
      unsubscribe();
      cache.clear();
    }
  });
});
