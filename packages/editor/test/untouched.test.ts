/** Looking at a song must not change its folder: for a library song the engine would write its .txt anew. Every request that isn't a GET
 * fails these tests unless it is named here, with its reason. */
import assert from 'node:assert/strict';
import { test } from 'node:test';
import type { TestContext } from 'node:test';
import { chartText } from '@uk/editor-model';
import { createEngineClient } from '@uk/engine-client';
import { FakeAudio, FakeEngine, memorySettings, songOf } from '../demo/fakes.ts';
import { openSession } from '../src/session.ts';
import type { Session, WindowName } from '../src/session.ts';
import { LINES, chart, pointAt, pressed, settle } from './helpers.ts';

/** The real client on an engine that answers what reads. Every request is noted. */
async function openWithRealClient(context: TestContext) {
  const requests: string[] = [];
  const song = songOf(chart(...LINES), 60);
  const data = await new FakeEngine({ song }).getEditorData('song');
  context.mock.method(globalThis, 'fetch', async (url: string, { method = 'GET' }: RequestInit = {}) => {
    requests.push(`${method} ${url.replace('http://engine/api', '')}`);
    return Response.json(url.includes('editor-data') ? data : {});
  });
  let now = 1000;
  const audio = new FakeAudio({ now: () => now, durationMs: 60_000 });
  const engine = createEngineClient({ baseUrl: 'http://engine/api', log: null });
  const session = await openSession({ id: 'song', engine, audio, host: { settings: memorySettings() }, now: () => now });
  session.resize(1000, 600);
  const pass = async (ms: number) => {
    for (let left = ms; left > 0; left -= 20) {
      now += 20;
      audio.tick();
      session.frame();
      await settle();
    }
  };
  await pass(100);
  return { session, requests, pass, key: (keys: string) => session.keyDown({ ...pressed(keys), timeStamp: (now += 200) }, 'page') };
}

/** They change the engine's session only, never the song's folder. */
const SESSION_ONLY: readonly string[] = [
  // Asks USDB for charts of the song, once, and keeps in the session that it did (`usdb_match` in creator/backend/main.py)
  'POST /usdb/match/song',
];
const told = (requests: readonly string[]) => requests.filter(r => !r.startsWith('GET ') && !SESSION_ONLY.includes(r));

const WINDOWS: { readonly [W in WindowName]: true } = {
  text: true, notes: true, selectAll: true, fixSpaces: true, help: true, layout: true, notSaved: true, tap: true, lowBpm: true,
  duet: true, tags: true, backups: true, files: true, usdb: true,
};

async function lookAround(session: Session, key: (keys: string) => boolean, pass: (ms: number) => Promise<void>): Promise<void> {
  session.pointer.down(pointAt(session, 14, 64));
  session.pointer.up(pointAt(session, 14, 64));
  session.pointer.menu({ ...pointAt(session, 14, 64), button: 2 });
  session.menu();
  session.closeMenu();
  session.pointer.move(pointAt(session, 30, 60));
  for (const keys of ['Tab', 'R', 'R', 'J', 'K', 'L', 'K', 'Mod+F', 'Escape', 'Mod+G', 'Escape', 'Shift+B', 'Escape', 'E', 'Escape', '9', '0', '.', 'Mod+C', 'Escape', 'Escape', 'ArrowRight', 'T', 'Shift+T', 'V', 'Shift+V', 'V']) key(keys);
  for (const window of Object.keys(WINDOWS) as WindowName[]) {
    session.openWindow(window);
    await pass(40);
    session.openWindow(null);
  }
  session.toggleDownbeatPanel();
  session.vibrato.open(session.state.editor.chart.notes[0]!.id);
  session.regenerate.open({ startMs: 1000, endMs: 2000, of: 'loop' });
  session.regenerate.set({ words: 'something else' });
  session.regenerate.close();
  session.voices.togglePitchLine();
  session.voices.setTolerance(1);
  session.song.refuseUsdb();
  session.setSource('original');
  session.setSpeed(0.5);
  session.setVolume(0.3);
  session.zoomTo(20);
  session.nextProblem();
  key('Space');
  await pass(1000);
  key('Space');
  await pass(100);
  session.setBpm(session.state.editor.chart.bpm);
}

test('open, look around, close: the engine is asked, never told', async context => {
  const { session, requests, key, pass } = await openWithRealClient(context);
  await lookAround(session, key, pass);
  assert.equal(await session.close(), true);
  for (const read of ['/editor-data/song', '/sessions/song/backups', '/song-output/song', '/assets/song']) assert.ok(requests.includes(`GET ${read}`), read);
  assert.deepEqual(told(requests), []);
});

test('the text applied as it is changes nothing either; an edit is saved once, after a backup', async context => {
  const { session, requests, key } = await openWithRealClient(context);
  session.openWindow('text');
  assert.equal(await session.applyText(chartText(session.stage.editor)), true);
  await session.save();
  assert.deepEqual(told(requests), []);
  session.pointer.down(pointAt(session, 14, 64));
  session.pointer.up(pointAt(session, 14, 64));
  key('ArrowUp');
  await session.close();
  assert.deepEqual(told(requests), ['POST /sessions/song/backup?auto=true', 'POST /save-editor/song']);
});
