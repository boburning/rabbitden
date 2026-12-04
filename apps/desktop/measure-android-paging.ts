import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { appendFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';

import { chromium } from 'playwright';
import type { Page } from 'playwright';
import { preview } from 'vite-plus';

const appRoot = fileURLToPath(new URL('./', import.meta.url));
const repoRoot = fileURLToPath(new URL('../../', import.meta.url));
const storyId = 'scenarios-androidlibrarypagingmeasurement--one-thousand-files';
const pageSize = 50;
const pageCount = 20;
const viewport = { width: 1280, height: 900 };

function git(...args: string[]) {
  return execFileSync('git', args, { cwd: repoRoot, encoding: 'utf8' }).trim();
}

async function readPage(page: Page, number: number) {
  const firstId = (number - 1) * pageSize + 1;
  await page
    .getByText(`Paging file ${String(firstId).padStart(4, '0')}.nes`, { exact: true })
    .waitFor({ state: 'visible' });
  const list = page.getByRole('list', { name: 'Saved files' });
  const names = await list.getByText(/^Paging file \d{4}\.nes$/).allTextContents();
  const ids = names.map((name) => Number(name.slice('Paging file '.length, -'.nes'.length)));
  assert.deepEqual(
    ids,
    Array.from({ length: pageSize }, (_, offset) => firstId + offset),
  );
  return ids;
}

async function measure() {
  assert.equal(
    git('status', '--porcelain'),
    '',
    'Measure a clean checkout of the recorded commit.',
  );
  const sourceCommit = git('rev-parse', 'HEAD');
  // Vite owns static serving and chooses an unused loopback port. Build Storybook
  // in this checkout immediately before running the diagnostic.
  const server = await preview({
    configFile: false,
    root: appRoot,
    logLevel: 'error',
    build: { outDir: 'storybook-static' },
    preview: { host: '127.0.0.1', port: 0, strictPort: true },
  });
  try {
    const baseUrl = server.resolvedUrls?.local[0];
    assert.ok(baseUrl, 'Vite did not provide a loopback preview URL.');
    const browser = await chromium.launch({ headless: true });
    try {
      const context = await browser.newContext({ viewport, reducedMotion: 'reduce' });
      const page = await context.newPage();
      page.setDefaultTimeout(10_000);
      const cdp = await context.newCDPSession(page);
      const iframe = new URL('iframe.html', baseUrl);
      iframe.searchParams.set('id', storyId);
      iframe.searchParams.set('viewMode', 'story');
      await page.goto(iframe.href, { waitUntil: 'networkidle' });
      await readPage(page, 1);

      const next = page.getByRole('button', { name: 'Next page', exact: true });
      const previous = page.getByRole('button', { name: 'Previous page', exact: true });
      // Exercise the route/query lifecycle before the first measurement.
      await next.click();
      await readPage(page, 2);
      await previous.click();
      const forwardFileIds = await readPage(page, 1);

      async function snapshot(stage: string, pageNumber: number) {
        // Let Query's zero-delay inactive-page collection run before sampling.
        await page.evaluate(() => new Promise<void>((resolve) => window.setTimeout(resolve, 0)));
        const renderedFileRows = await page
          .getByRole('list', { name: 'Saved files' })
          .getByRole('listitem')
          .count();
        const domBeforeGc = await cdp.send('Memory.getDOMCounters');
        await cdp.send('HeapProfiler.collectGarbage');
        const heapAfterGc = await cdp.send('Runtime.getHeapUsage');
        const domAfterGc = await cdp.send('Memory.getDOMCounters');
        return { stage, pageNumber, renderedFileRows, domBeforeGc, heapAfterGc, domAfterGc };
      }

      const measurements = [await snapshot('first-page-after-warmup', 1)];
      for (let number = 2; number <= pageCount; number += 1) {
        await next.click();
        forwardFileIds.push(...(await readPage(page, number)));
      }
      assert.equal(await next.getAttribute('aria-disabled'), 'true');
      measurements.push(await snapshot('last-page', pageCount));

      const returnFileIds: number[] = [];
      for (let number = pageCount - 1; number >= 1; number -= 1) {
        await previous.click();
        returnFileIds.push(...(await readPage(page, number)));
      }
      assert.equal(await previous.getAttribute('aria-disabled'), 'true');
      measurements.push(await snapshot('returned-first-page', 1));
      assert.equal(new Set(forwardFileIds).size, pageCount * pageSize);

      return {
        recordedAt: new Date().toISOString(),
        sourceCommit,
        chromiumVersion: browser.version(),
        nodeVersion: process.version,
        platform: process.platform,
        architecture: process.arch,
        workflowRunId: process.env.GITHUB_RUN_ID ?? null,
        workflowRunAttempt: process.env.GITHUB_RUN_ATTEMPT ?? null,
        storyId,
        viewport,
        pageSize,
        pageCount,
        warmupPages: [1, 2, 1],
        measurements,
        forwardFileIds,
        returnFileIds,
      };
    } finally {
      await browser.close();
    }
  } finally {
    await new Promise<void>((resolve, reject) => {
      server.httpServer.close((error) => (error ? reject(error) : resolve()));
    });
  }
}

const report = JSON.stringify(await measure(), null, 2);
process.stdout.write(`${report}\n`);
if (process.env.GITHUB_STEP_SUMMARY)
  await appendFile(
    process.env.GITHUB_STEP_SUMMARY,
    ['### One-off Android paging observation', '', '```json', report, '```', ''].join('\n'),
  );
