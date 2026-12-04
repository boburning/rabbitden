import type { LibraryOverview } from '@rabbitden/contracts';
import {
  environmentManager,
  MutationObserver,
  onlineManager,
  QueryObserver,
} from '@tanstack/react-query';
import { afterEach, describe, expect, it, vi } from 'vite-plus/test';

import {
  createLibraryScenario,
  createPagedLibraryScenario,
  fixtureScanReport,
} from '../scenarios/library-scenarios';
import { createFixtureClient } from './application-client';
import {
  applicationKeys,
  capabilitiesQueryOptions,
  libraryOverviewQueryOptions,
  libraryPageQueryOptions,
  retroAchievementsCheckMutationOptions,
  scanIssueQueryOptions,
  scanMutationOptions,
  selectFolderMutationOptions,
} from './library-queries';
import { libraryPageRequest } from './library-search';
import { createApplicationQueryClient } from './query-client';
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
    const cache = createApplicationQueryClient();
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

  it('preserves remote retry and reconnect recovery without local policy overrides', async () => {
    vi.useFakeTimers();
    environmentManager.setIsServer(() => false);
    const readRemote = vi
      .fn<() => Promise<number>>()
      .mockRejectedValueOnce(new Error('Temporary network failure.'))
      .mockResolvedValue(1);
    const cache = createApplicationQueryClient();
    cache.mount();
    const observer = new QueryObserver(cache, {
      queryKey: ['remote-policy-regression'],
      queryFn: readRemote,
    });
    const unsubscribe = observer.subscribe(() => undefined);
    try {
      await vi.advanceTimersByTimeAsync(1_000);
      expect(readRemote).toHaveBeenCalledTimes(2);
      expect(observer.getCurrentResult().data).toBe(1);
      onlineManager.setOnline(false);
      onlineManager.setOnline(true);
      await vi.advanceTimersByTimeAsync(0);
      expect(readRemote).toHaveBeenCalledTimes(3);
    } finally {
      unsubscribe();
      cache.unmount();
      cache.clear();
    }
  });
});

describe('bounded inventory reads', () => {
  it('rejects a page from another revision and recovers with a matching overview', async () => {
    const client = createPagedLibraryScenario();
    const cache = createApplicationQueryClient();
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
    const cache = createApplicationQueryClient();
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
      const cache = createApplicationQueryClient();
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

  it('completes offline operations and refreshes data before success callbacks', async () => {
    onlineManager.setOnline(false);
    const client = createLibraryScenario('offline');
    const cache = createApplicationQueryClient();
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
      const picker = new MutationObserver(cache, selectFolderMutationOptions(client));
      const root = await picker.mutate();
      if (!root) throw new Error('The fixture must supply its synthetic folder.');
      const report = await scanner.mutate(
        { kind: 'path', rootPath: root },
        { onSuccess: onScanSuccess },
      );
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
    const cache = createApplicationQueryClient();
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
