import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { describe, test } from 'node:test';
import { FakeSongbook, madeUpCode } from '../demo/fake-songbook.ts';
import { isOpenToAll, linkText, portOf, squareSize } from '../src/songbook.ts';
import en from '../languages/en.json' with { type: 'json' };
import type { Translate } from '../src/texts.ts';

const t: Translate = (key, ...args) => en[key].replace(/\{(\d)\}/g, (_, i) => String(args[i]));
const read = (path: string) => readFileSync(new URL(path, import.meta.url), 'utf8');
const camel = (name: string) => name.replace(/_(\w)/g, (_, letter: string) => letter.toUpperCase());

describe('as the core has it', () => {
  const rust = read('../../../crates/uk-songbook/src/songbook.rs');
  const page = read('../src/songbook-host.ts');

  test('the status has the same fields in the same order', () => {
    const there = [.../pub struct SongbookStatus \{([^}]*)\}/.exec(rust)![1]!.matchAll(/^ {4}pub (\w+):/gm)].map(m => camel(m[1]!));
    const here = [.../interface SongbookStatus \{([^}]*)\}/.exec(page)![1]!.matchAll(/^ {2}readonly (\w+):/gm)].map(m => m[1]);
    assert.deepEqual(here, there);
  });

  test('the link has the same states', () => {
    const body = /pub enum PublicLink \{([\s\S]*?)\n\}/.exec(rust)![1]!;
    const there = [...body.matchAll(/^ {4}([A-Z]\w+)/gm)].map(m => m[1]!.toLowerCase());
    assert.deepEqual([...page.matchAll(/state: '(\w+)'/g)].map(m => m[1]), there);
  });

  test('every command of the host is a function there', () => {
    const commands = [.../interface SongbookHost \{([\s\S]*?)\n\}/.exec(page)![1]!.matchAll(/^ {2}(\w+)\(/gm)].map(m => m[1]!);
    assert.equal(commands.length, 9);
    const snake = (name: string) => name.replace(/[A-Z]/g, letter => `_${letter.toLowerCase()}`);
    // The displays', not the songbook's
    assert.deepEqual(commands.filter(name => name !== 'setCodeFullScreen' && !new RegExp(`pub (async )?fn ${snake(name)}\\(`).test(rust)), []);
  });
});

describe('what the panel says', () => {
  test('how far the link is; nothing once there is an address', () => {
    assert.deepEqual([
      linkText(t, { state: 'off' }), linkText(t, { state: 'connecting' }), linkText(t, { state: 'reconnecting' }), linkText(t, { state: 'open', url: 'https://x' }),
      linkText(t, { state: 'failed', reason: 'cloudflared is missing' }),
    ], ['', 'Connecting…', 'Reconnecting…', '', 'cloudflared is missing']);
  });

  test('the warning: a public link without a PIN', () => {
    const { status } = new FakeSongbook().view;
    assert.deepEqual([[true, false], [true, true], [false, false]].map(([isPublic, pinEnabled]) => isOpenToAll({ ...status, isPublic: isPublic!, pinEnabled: pinEnabled! })), [true, false, false]);
  });

  test('a port', () => assert.deepEqual(['8090', ' 1024 ', '65535', '80', '65536', '', '80a0', '8090.5', '-8090'].map(portOf), [8090, 1024, 65535, null, null, null, null, null, null]));
});

test('a square of the code is a whole number of the screen\'s pixels, as many as there is room for', () => {
  assert.deepEqual([squareSize(33, 180, 1), squareSize(41, 180, 1), squareSize(41, 180, 1.5), squareSize(41, 180, 2)], [5, 4, 4, 4]);
  assert.ok([1, 1.25, 1.5, 1.75, 2].every(ratio => Number.isInteger(Number((squareSize(41, 180, ratio) * ratio).toFixed(9))) && squareSize(41, 180, ratio) * 41 <= 180));
  assert.equal(squareSize(300, 180, 1), 1, 'larger than its room rather than unreadable');
});

describe('a songbook that pretends', () => {
  const now = () => Promise.resolve();

  test('has a code only while a guest can open it', async () => {
    let opens = () => {};
    const songbook = new FakeSongbook(ms => (ms > 1000 ? new Promise(done => (opens = done)) : now()));
    const side = () => songbook.view.qr?.length ?? null;
    assert.equal(side(), null);
    await songbook.start();
    assert.equal(side(), 41);
    await songbook.stop();
    await songbook.setPublic(true);
    await songbook.start();
    assert.deepEqual([songbook.view.status.link.state, side()], ['connecting', null]);
    opens();
    await now();
    assert.deepEqual([songbook.view.status.link.state, side()], ['open', 41]);
    songbook.setLink({ state: 'reconnecting' });
    assert.equal(side(), null);
  });

  test('its code fills the screens until the songbook stops', async () => {
    const songbook = new FakeSongbook(now);
    await songbook.start();
    await songbook.setCodeFullScreen(true);
    assert.equal(songbook.view.isCodeFullScreen, true);
    await songbook.stop();
    assert.deepEqual([songbook.view.isCodeFullScreen, songbook.view.qr], [false, null]);
  });

  test('says why it could not start', async () => {
    const songbook = new FakeSongbook(now);
    songbook.cannotStart = 'Cannot listen on port 8090: it is in use';
    await songbook.start();
    assert.deepEqual([songbook.view.status.isRunning, songbook.view.status.error], [false, 'Cannot listen on port 8090: it is in use']);
    await songbook.start();
    assert.deepEqual([songbook.view.status.isRunning, songbook.view.status.error], [true, null]);
  });

  test('its squares have three corners and a white edge', () => {
    const code = madeUpCode('http://192.168.1.23:8090');
    assert.ok(code[0]!.every(dark => !dark));
    assert.deepEqual([code[4]![4], code[5]![5], code[6]![6], code[4]![36], code[36]![4]], [true, false, true, true, true]);
  });
});
