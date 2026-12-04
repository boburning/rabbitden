import assert from 'node:assert/strict';
import test from 'node:test';

import { hasDirectChildListener } from './linux-listener.ts';

const driverPid = 42;
const nativePid = '123';
const directChildStatus = 'Name:\tWebKitWebDriver\nTgid:\t123\nPid:\t123\nPPid:\t42\n';

void test('accepts a native listener whose PID and direct parent match', async () => {
  assert.equal(
    await hasDirectChildListener(['122', nativePid], driverPid, (pid) =>
      Promise.resolve(pid === nativePid ? directChildStatus : 'Pid:\t122\nPPid:\t41\n'),
    ),
    true,
  );
});

void test('rejects a listener with the expected driver name but a different parent', async () => {
  assert.equal(
    await hasDirectChildListener([nativePid], driverPid, () =>
      Promise.resolve(directChildStatus.replace('PPid:\t42', 'PPid:\t142')),
    ),
    false,
  );
});

void test('rejects missing, malformed, ambiguous or mismatched process identity', async () => {
  for (const status of [
    'Tgid:\t123\nPPid:\t42\n',
    'Pid:\t123\n',
    'Pid:\t124\nPPid:\t42\n',
    'Pid:\t123junk\nPPid:\t42\n',
    'Pid:\t123\nPPid:\t42junk\n',
    'Pid:\t123\nPPid:\t42\nPPid:\tinvalid\n',
  ]) {
    assert.equal(
      await hasDirectChildListener([nativePid], driverPid, () => Promise.resolve(status)),
      false,
      status,
    );
  }
});

void test('treats a process disappearing during status inspection as unready', async () => {
  for (const code of ['ENOENT', 'ESRCH']) {
    const error = Object.assign(new Error('process disappeared'), { code });
    assert.equal(
      await hasDirectChildListener([nativePid], driverPid, () => Promise.reject(error)),
      false,
      code,
    );
  }
});

void test('preserves unexpected status read errors', async () => {
  const error = Object.assign(new Error('permission denied'), { code: 'EACCES' });
  await assert.rejects(
    hasDirectChildListener([nativePid], driverPid, () => Promise.reject(error)),
    (caught: unknown) => caught === error,
  );
});
