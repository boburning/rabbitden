import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdir, readFile, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import type { TestContext } from 'node:test';

import { createNativeFixture, isRecord } from './linux-fixture.ts';

export async function retroAchievements(t: TestContext) {
  const { scratch, folder, source, bytes, runCli, readCli, start } = await createNativeFixture(t);
  runCli('scan', folder);
  const [firstEntry] = readCli('library').entries;
  assert(firstEntry, 'The scanned entry was missing');
  const activeSession = await start();
  const fileChoice = activeSession.$('button*=fixture.nes');
  await fileChoice.waitForDisplayed();
  await fileChoice.click();
  const raDetail = activeSession.$('.compatibility-detail');
  await raDetail.$('p=No saved file check').waitForDisplayed();
  const checkFile = raDetail.$('button=Check file');
  await activeSession.execute(
    (button: unknown) => {
      if (!(button instanceof HTMLElement)) throw new Error('The check control was missing');
      button.focus();
    },
    await checkFile.getElement(),
  );
  await activeSession.keys(['Enter']);
  await raDetail.$('p=No match in imported public listings').waitForDisplayed();
  assert.equal(
    await activeSession.execute(() => document.activeElement?.textContent?.trim()),
    'Check file',
  );
  const identity = () => runCli('ra-identity', firstEntry.id, '--system-id', '7');
  const unknown = identity();
  assert(isRecord(unknown) && unknown.state === 'unknown' && isRecord(unknown.observation));
  const raHash = unknown.observation.raHash;
  assert.equal(raHash, 'ce338fe6899778aacfc28414f2d9498b');
  const capture = join(scratch, 'synthetic-ra-capture.json');
  await writeFile(
    capture,
    JSON.stringify({
      formatVersion: 1,
      systemId: 7,
      pageGameId: 910000001,
      sourceUrl: 'https://retroachievements.org/game/910000001/hashes',
      title: 'Synthetic cartridge listing',
      capturedAt: '2026-01-01T00:00:00Z',
      listedHashCount: 1,
      hashes: [{ md5: raHash, labels: [] }],
    }),
  );
  runCli('import-ra-capture', capture);
  const indexCapture = join(scratch, 'synthetic-ra-game-index.json');
  await writeFile(
    indexCapture,
    JSON.stringify({
      formatVersion: 1,
      systemId: 7,
      offset: 0,
      requestedCount: 1,
      receivedCount: 1,
      statusCode: 200,
      sourceUrl: 'https://retroachievements.org/API/API_GetGameList.php?i=7&h=1&o=0&c=1',
      capturedAt: '2026-01-02T00:00:00Z',
      response: [
        {
          ID: 910000002,
          ConsoleID: 7,
          Title: 'Synthetic index owner',
          NumAchievements: 3,
          DateModified: null,
          ImageIcon: null,
          Hashes: [raHash],
        },
      ],
    }),
  );
  runCli('import-ra-game-index', indexCapture);
  await activeSession.$('button[aria-label="Close file details"]').click();
  await fileChoice.click();
  await raDetail.$('p=Listed as compatible').waitForDisplayed();
  assert.equal(await raDetail.$('strong').getText(), 'Synthetic cartridge listing');
  await raDetail.$('p=Public listing page 910000001').waitForDisplayed();
  await raDetail.$('p=Matched Synthetic index owner in the saved game index.').waitForDisplayed();
  await raDetail.$('p=Indexed RetroAchievements game 910000002').waitForDisplayed();
  await raDetail.$('dt=Index source').waitForDisplayed();
  await raDetail.$('dd*=Offline capture').waitForDisplayed();
  const profileSetupLink = 'a=Choose a profile for Library progress';
  const profileSetup = raDetail.$('section.ra-saved-progress').$(profileSetupLink);
  await profileSetup.waitForDisplayed();
  assert.equal(
    await activeSession.execute(
      (link) => link.getAttribute('href'),
      await profileSetup.getElement(),
    ),
    '/#/retroachievements',
  );
  await profileSetup.click();
  const profileForm = activeSession.$(
    '//form[.//h2[normalize-space(.) = "Library progress profile"]]',
  );
  await profileForm.waitForDisplayed();
  await profileForm.$('input[name="profile"]').waitForDisplayed();
  await profileForm.$('button=Find profile').waitForDisplayed();

  await activeSession.$('.desktop-sidebar nav.primary-navigation a[href="/#/library"]').click();
  const fixtureDetails = activeSession.$('button[aria-label="View details for fixture.nes"]');
  await fixtureDetails.waitForDisplayed();
  await fixtureDetails.click();
  const savedProgress = activeSession.$('.compatibility-detail section.ra-saved-progress');
  await savedProgress.$(profileSetupLink).waitForDisplayed();
  const accountUlid = '00000000000000000000000ABC';
  execFileSync(
    '/usr/bin/python3',
    [
      '-c',
      `import sqlite3, sys
database, account = sys.argv[1:]
with sqlite3.connect(database) as connection:
    connection.execute(
        "INSERT INTO ra_account_profiles VALUES (?, 'Synthetic player', 90, 25, 0, ?, '2026-01-02T00:00:00Z', ?)",
        (account, f'https://retroachievements.org/API/API_GetUserProfile.php?u={account}', 'c' * 64))
    connection.execute(
        """INSERT INTO ra_account_game_progress
           (account_ulid, game_id, system_id, title, published_achievements, unlocked_achievements,
            hardcore_unlocks, award_kind, awarded_at, source_url, fetched_at, response_sha256)
           VALUES (?, 910000002, 7, 'Synthetic index owner', 3, 3, 2, 'beaten-softcore',
                   '2026-01-01T00:00:00Z', ?, '2026-01-02T00:00:00Z', ?)""",
        (account, f'https://retroachievements.org/API/API_GetGameInfoAndUserProgress.php?g=910000002&u={account}&a=1', 'd' * 64))`,
      join(readCli('doctor').dataDirectory, 'library.sqlite3'),
      accountUlid,
    ],
    { timeout: 10_000, killSignal: 'SIGKILL' },
  );
  runCli('ra-account', 'select', accountUlid);
  const progress = runCli('ra-game-progress', '910000002');
  assert(isRecord(progress) && isRecord(progress.highestAward));
  assert.equal(progress.accountUlid, accountUlid);
  assert.equal(progress.highestAward.kind, 'beaten_casual');
  await savedProgress.$('button[aria-label="Reload saved progress"]').click();
  await savedProgress.$('p=Synthetic player').waitForDisplayed();
  await savedProgress.$('dd=Beaten (Casual)').waitForDisplayed();
  await savedProgress.$('dd=2 of 3').waitForDisplayed();
  const ownership = runCli('ra-game-ownership', firstEntry.id, '--system-id', '7');
  assert(isRecord(ownership) && isRecord(ownership.ownership));
  assert.equal(ownership.ownership.state, 'matched');
  assert(isRecord(ownership.ownership.game));
  assert.equal(ownership.ownership.game.gameId, 910000002);
  const listed = identity();
  assert(isRecord(listed) && listed.state === 'listed_compatible');
  assert.deepEqual(listed.observation, unknown.observation);
  assert.deepEqual(await readFile(source), bytes);
  const raCaptures = process.env.RABBITDEN_NATIVE_RA_CAPTURES;
  if (raCaptures) {
    await mkdir(raCaptures, { recursive: true });
    for (const [label, width, height] of [
      ['desktop', 1360, 900],
      ['compact', 620, 540],
    ] as const) {
      await activeSession.setWindowSize(width, height);
      await activeSession.execute(
        (section: unknown) => {
          if (!(section instanceof HTMLElement)) throw new Error('File details were missing');
          section.scrollIntoView({ block: 'center' });
        },
        await savedProgress.getElement(),
      );
      assert(
        await activeSession.execute(
          () => document.documentElement.scrollWidth <= window.innerWidth,
        ),
        'The RA check overflowed the native window',
      );
      await activeSession.saveScreenshot(join(raCaptures, `ra-check-${label}.png`));
    }
    await activeSession.setWindowSize(1360, 900);
  }
  console.log(
    'Native File details displayed separate listing and game index results, plus saved account progress.',
  );
}
