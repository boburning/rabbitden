import { afterEach, describe, expect, it } from 'vite-plus/test';
import { MutationObserver, onlineManager, QueryObserver } from '@tanstack/react-query';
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

afterEach(() => onlineManager.setOnline(true));

describe('local application operations', () => {
  it('reads, chooses a folder, and scans while the browser reports offline', async () => {
    onlineManager.setOnline(false);
    const client = createLibraryScenario('offline');
    const cache = createApplicationQueryClient();
    const observer = new QueryObserver(cache, libraryQueryOptions(client));
    const unsubscribe = observer.subscribe(() => undefined);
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
      const scanner = new MutationObserver(cache, scanMutationOptions(client, cache));
      const report = await scanner.mutate(root);
      expect(report.complete).toBe(true);
      expect(cache.getQueryData(applicationKeys.library(client.id))).toHaveProperty(
        'lastScan',
        report,
      );
    } finally {
      unsubscribe();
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
