import assert from 'node:assert/strict';
import { test } from 'node:test';
import { fakeRoom } from '../demo/room.ts';
import { choose, PORT, toggle } from '../src/room.ts';
import { COLUMNS } from '../src/settings-host.ts';

test('new songs default to everyone, excluding players who left', () => {
  assert.deepEqual(choose([3], [1,2], 2), [2]);
  assert.deepEqual(choose([2], [1,2], 1), []);
});
test('ports exclude system ports and step by one', () => {
  assert.equal(PORT.at(0), 1024);
  assert.equal(PORT.at(1), 65535);
  assert.equal(PORT.next(8080, 1), 8081);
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
