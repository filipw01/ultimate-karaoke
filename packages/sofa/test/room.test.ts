import assert from 'node:assert/strict';
import { test } from 'node:test';
import { fakeRoom } from '../demo/room.ts';
import { choose, portOf, toggle } from '../src/room.ts';
import { COLUMNS } from '../src/settings-host.ts';

test('new songs default to everyone, excluding players who left', () => {
  assert.deepEqual(choose([3], [1,2], 2), [2]);
  assert.deepEqual(choose([2], [1,2], 1), []);
});
test('a typed port is a whole number without the system ports', () => {
  assert.deepEqual(['1024', ' 8081 ', '65535'].map(portOf), [1024, 8081, 65535]);
  assert.deepEqual(['', '80', '1023', '65536', '80.5', '-8080', '0x2000', 'abc'].map(portOf), Array(8).fill(null));
});
test('all fifteen optional columns can be switched independently', () => {
  assert.equal(COLUMNS.length, 15);
  for (const c of COLUMNS) assert.deepEqual(toggle(COLUMNS, c), COLUMNS.filter(x => x !== c));
});
test('light theme is independent of effects', async () => {
  const { video } = fakeRoom([]);
  await video.host.changeSettings({ lightTheme: true });
  assert.deepEqual(video.view, { lightTheme: true, reduceEffects: false });
});

import { HEIGHTS, MINUTES, MIC_GAIN, TOLERANCE, TOOLS } from '../src/room.ts';
import { GROUPS, shortcuts } from '../src/shortcuts.ts';

test('Making songs keeps the editor limits and format choices', () => {
  assert.deepEqual(HEIGHTS, [360,480,720,1080]);
  assert.deepEqual(MINUTES, [5,10,30,60]);
  assert.equal(MIC_GAIN.next(1,1), 1.05);
  assert.equal(TOLERANCE.next(3,1), 3);
  assert.equal(Object.keys(TOOLS).length, 17);
});
test('engine can reuse the app account without logging credentials', async () => {
  const calls: string[] = [];
  const { online } = fakeRoom(calls);
  await online.host.login('app','a','test-only');
  await online.host.useAppLogin();
  await online.host.logout('app');
  assert.deepEqual(online.view.accounts, { app: null, engine: 'a' });
  assert.deepEqual(calls, []);
});
test('interface language and song language are independent', async () => {
  const { language, making } = fakeRoom([]);
  await language.host.chooseLanguage('pl');
  assert.equal(language.view.language, 'pl');
  assert.equal(making.view.language, 'en');
});
test('all six current shortcut groups have text and bindings', () => {
  const keys = shortcuts(k => k);
  assert.equal(GROUPS.length, 6);
  for (const group of GROUPS) assert.ok(keys[group].every(([key, text]) => key && text));
});
test('restore needs a restart, backing up does not', async () => {
  const { log } = fakeRoom([]);
  await log.host.backUp();
  assert.equal(log.view.restartNeeded, false);
  await log.host.restore();
  assert.equal(log.view.restartNeeded, true);
});
