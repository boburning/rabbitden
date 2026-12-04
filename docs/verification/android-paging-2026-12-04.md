# Android paging observation — December 4, 2026

The Android Library component reached **1,000 distinct synthetic files across 20 pages** and returned through the previous pages to the first page. Every visited page contained the expected 50 file names in order. The three sampled states each rendered 50 rows, with 1,287–1,288 DOM nodes after garbage collection. JavaScript used heap increased from 12,320,084 to 13,076,804 bytes over the traversal.

This completes the bounded DOM/heap observation requested in [#253](https://github.com/boburning/rabbitden/issues/253). It does not establish an Android memory limit, a maximum supported library size, or the absence of leaks.

## Execution and source

The diagnostic passed in the existing Chromium frontend job of [CI run 47428809787](https://github.com/boburning/rabbitden/actions/runs/47428809787/job/145376453303), step **Measure bounded Android paging once**, at **2026-12-04 21:29:05 UTC**. The complete measurements, ordered file IDs, exact diagnostic/fixture source and source hashes are in the [machine-readable record](android-paging-2026-12-04.json).

| Item | Recorded value |
| --- | --- |
| Runner | Ubuntu 24.04, x64 |
| Chromium | 159.0.8154.6 |
| Node | 24.22.3 |
| Storybook / Vite+ / Playwright | 11.0.1 / 1.9.0 / 1.65.2 |
| Viewport | 1280 × 900 |
| App baseline | `d88de42e0a258b91143ebeb66a90af08e694382e` |
| Published diagnostic head | `4aecc003183516a189c7e311fe9b94c9e1f64b57` |
| Executed PR merge commit | `f73375ab9c826ebaf49a34937b8ffb4a046ef322` |
| Source tree at both diagnostic and executed commits | `676ab68a454a9d37c82192f4a9747b9825377c79` |

The executed commit was fetched independently. Its parents are the recorded app baseline and published diagnostic head, and its tree exactly equals the diagnostic head's tree. The diagnostic also required a clean checkout before launching Chromium. This record establishes the observation's source; final PR merge checks retain their separate results.

## Method

The static Storybook fixture uses the production Android Library component through the existing `ApplicationScenario`, application client, Query client and TanStack memory router. The fixture generates only the requested page of 50 records. It has no full 1,000-record array in the renderer and no mock call-history recorder.

The Playwright driver first visits pages 1, 2 and 1 to warm the navigation path. It then visits all 20 pages in order and returns through pages 19 to 1. Each page must show exactly its expected 50 names in order. Next is unavailable on page 20, and Previous is unavailable on page 1. The archived output contains the 1,000 forward IDs and 950 return IDs; both complete sequences were also independently checked when recording this evidence.

At the warmed first page, final page and returned first page, the driver waits for a zero-delay browser timer, counts list rows and reads `Memory.getDOMCounters`. It then calls `HeapProfiler.collectGarbage`, followed by `Runtime.getHeapUsage` and another DOM-counter read. It does not assert a heap or DOM performance threshold.

## Observed results

| Sample | Rendered rows | DOM nodes before GC | DOM nodes after GC | JS used heap after GC, bytes | JS used heap after GC, MiB |
| --- | ---: | ---: | ---: | ---: | ---: |
| First page after warmup | 50 | 2,036 | 1,287 | 12,320,084 | 11.75 |
| Page 20 | 50 | 6,264 | 1,288 | 12,963,588 | 12.36 |
| Returned first page | 50 | 6,267 | 1,288 | 13,076,804 | 12.47 |

After GC, all three samples had one document and 212 JavaScript event listeners. The raw record also retains pre-GC document/listener counts, allocated heap, embedder heap and backing-storage bytes.

The observation shows that rendered rows did not accumulate as the driver traversed this fixture. Post-GC DOM counts were nearly unchanged. JavaScript used heap was **756,720 bytes higher, or 6.14%**, after returning to the first page. That increase is part of the result, not a failed threshold or proof of a particular retaining owner. `ApplicationScenario` uses memory history, which retains navigation entries and cursor state; the sampled heap also includes Storybook, React, Query and other renderer state.

Three snapshots cannot establish Query cache eviction, leak freedom, peak memory, steady-state behavior or total process memory. Forced GC differs from normal collection scheduling. Synthetic metadata does not measure native storage-provider/SQLite reads, IPC, realistic cursor sizes, game-file payloads or query latency. The driver records returned file IDs in its Node process, outside the measured renderer.

This was Linux Chromium at the recorded viewport. It was not Android WebView or a native Android process. The API 35 native crashes and low-memory termination remain unresolved under [#20](https://github.com/boburning/rabbitden/issues/20); the separately passed API 36 journeys do not establish a fix for API 35.

## Reproduction and cleanup

Use a disposable worktree at published diagnostic commit `4aecc003183516a189c7e311fe9b94c9e1f64b57`, whose complete source tree matches the executed merge commit. Then run:

```sh
vp install --frozen-lockfile
vp -C apps/desktop exec playwright install --with-deps chromium
vp -C apps/desktop run build:storybook
vp -C apps/desktop run measure:android-paging
```

The hosted route was used because the local continuation environment had no working Chromium binary and its browser download was denied. The existing hosted job already installs the locked browser. No dependency, paid runner or new service was added.

After capture, the temporary branch-specific CI step, diagnostic script, fixture story, package command and checking configuration were removed. The dated source and results remain in the record. No recurring benchmark job or gate was added. Existing paging behavior stories retain their separate role.
