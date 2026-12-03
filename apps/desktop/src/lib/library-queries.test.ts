import { afterEach, describe, expect, it, vi } from 'vite-plus/test';
import {
  environmentManager,
  MutationObserver,
  onlineManager,
  QueryObserver,
} from '@tanstack/react-query';
import { createApplicationQueryClient } from './query-client';
import {
  applicationKeys,
  capabilitiesQueryOptions,
  libraryQueryOptions,
  scanMutationOptions,
  selectFolderMutationOptions,
} from './library-queries';
import { createLibraryScenario, fixtureScanReport } from '../scenarios/library-scenarios';
import { sampleLibrary } from './samples';
import type { LibrarySnapshot } from '@rabbitden/contracts';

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
      readLibrary: vi.fn(async () => {
        throw new Error('Local database unavailable.');
      }),
      readCapabilities: vi.fn(async () => {
        throw new Error('Native capabilities unavailable.');
      }),
    };
    const cache = createApplicationQueryClient();
    const observers = [
      new QueryObserver(cache, libraryQueryOptions(client)),
      new QueryObserver(cache, capabilitiesQueryOptions(client)),
    ];
    const unsubscribe = observers.map((observer) => observer.subscribe(() => undefined));
    try {
      await vi.advanceTimersByTimeAsync(10_000);
      expect(client.readLibrary).toHaveBeenCalledTimes(1);
      expect(client.readCapabilities).toHaveBeenCalledTimes(1);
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

describe('local application operations', () => {
  it('completes offline operations and refreshes data before success callbacks', async () => {
    onlineManager.setOnline(false);
    const client = createLibraryScenario('offline');
    const cache = createApplicationQueryClient();
    const observer = new QueryObserver(cache, libraryQueryOptions(client));
    const unsubscribe = observer.subscribe(() => undefined);
    const scanner = new MutationObserver(cache, scanMutationOptions(client, cache));
    const unsubscribeScanner = scanner.subscribe(() => undefined);
    const onScanSuccess = vi.fn(() =>
      cache.getQueryData<LibrarySnapshot>(applicationKeys.library(client.id)),
    );
    try {
      const snapshot = await cache.fetchQuery(libraryQueryOptions(client));
      expect(snapshot.entries).toHaveLength(6);
      expect(await cache.fetchQuery(capabilitiesQueryOptions(client))).toHaveProperty(
        'localInventory',
        true,
      );
      const picker = new MutationObserver(cache, selectFolderMutationOptions(client));
      const root = await picker.mutate();
      if (!root) throw new Error('The fixture must supply its synthetic folder.');
      const report = await scanner.mutate(root, { onSuccess: onScanSuccess });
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
      readLibrary: async () => structuredClone(snapshot),
      scanFolder: async () => {
        snapshot.lastScan = partial;
        throw new Error('Scan interrupted after evidence was saved.');
      },
    };
    const cache = createApplicationQueryClient();
    const observer = new QueryObserver(cache, libraryQueryOptions(client));
    const unsubscribe = observer.subscribe(() => undefined);
    try {
      await cache.fetchQuery(libraryQueryOptions(client));
      const scanner = new MutationObserver(cache, scanMutationOptions(client, cache));
      await expect(scanner.mutate(partial.rootPath)).rejects.toThrow(
        'Scan interrupted after evidence was saved.',
      );
      expect(cache.getQueryData(applicationKeys.library(client.id))).toEqual(snapshot);
      expect(snapshot.entries).toHaveLength(6);
      expect(snapshot.lastScan?.complete).toBe(false);
    } finally {
      unsubscribe();
      cache.clear();
    }
  });
});
