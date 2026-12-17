import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createEngineClient } from '../src/index.ts';
import { fakeEngine, json } from './fakeEngine.ts';

const PLAN = { rerun: ['align', 'notes', 'write'], reused: ['download', 'separate'], settings: { align: { engine: 'legacy' } } };

test('the queue with the steps of each song', async () => {
  const step = { step: 'separate', state: 'failed', settings: { engine: 'roformer' }, reused: false, seconds: 1.5, error: 'x' };
  const { baseUrl } = await fakeEngine({ 'GET /api/processing-queue': { items: [{ id: 'ab12', steps: [step] }], paused: true } });
  const { items, paused } = await createEngineClient({ baseUrl, log: null }).getProcessingQueue();
  assert.equal(paused, true);
  const [separate] = items[0]!.steps;
  // The settings have the type of their step
  assert.equal(separate?.step === 'separate' && separate.settings.engine, 'roformer');
});

test('retry, plan, pause, resume, remove and library regeneration ask for what they should', async () => {
  const { baseUrl, received } = await fakeEngine({
    'POST /api/processing-queue/ab12/retry': PLAN,
    'POST /api/processing-queue/retry': { queued: [{ id: 'ab12', ...PLAN }], refused: [{ id: 'cd34', status: 409, detail: 'Busy' }] },
    'POST /api/processing-queue/library': { session_id: 'ef56', ...PLAN },
    'POST /api/processing-queue/pause': { paused: true },
    'POST /api/processing-queue/resume': { paused: false },
    'DELETE /api/processing-queue/ab12': { status: 'ok' },
  });
  const engine = createEngineClient({ baseUrl, log: null });
  const retry = { from_step: 'align', settings: { align: { engine: 'legacy' }, notes: { melisma: null } } } as const;

  assert.deepEqual((await engine.planQueueRetry('ab12', retry)).rerun, ['align', 'notes', 'write']);
  await engine.retryQueuedSong('ab12', { ...retry, artist: 'Artist', title: 'Title', replace_done: true });
  const { queued, refused } = await engine.retryQueuedSongs(['ab12', 'cd34'], retry);
  assert.deepEqual([queued[0]!.id, refused[0]!.detail], ['ab12', 'Busy']);
  assert.equal((await engine.queueLibraryChart('/songs', 'A - B/A - B.txt')).session_id, 'ef56');
  assert.equal((await engine.pauseQueue(true)).paused, true);
  assert.equal((await engine.pauseQueue(false)).paused, false);
  await engine.removeQueuedSong('ab12');

  assert.deepEqual(received.map(({ method, path, body }) => [`${method} ${path.slice('/api/processing-queue'.length)}`, body && JSON.parse(body)]), [
    ['POST /ab12/retry', { ...retry, dry_run: true }],
    ['POST /ab12/retry', { ...retry, artist: 'Artist', title: 'Title', replace_done: true }],
    ['POST /retry', { ...retry, ids: ['ab12', 'cd34'] }],
    ['POST /library', { folder: '/songs', chart: 'A - B/A - B.txt' }],
    ['POST /pause', ''],
    ['POST /resume', ''],
    ['DELETE /ab12', ''],
  ]);
});

test("a retry that isn't possible says why", async () => {
  const detail = 'This chart is marked done. Confirm that it may be replaced.';
  const { baseUrl } = await fakeEngine({ 'POST /api/processing-queue/ab12/retry': (_, response) => json(response, 409, { detail }) });
  await assert.rejects(createEngineClient({ baseUrl, log: null }).retryQueuedSong('ab12', {}), { status: 409, detail });
});

test('the words of the chart, shorter passages, and the memory', async () => {
  const released = { waiting: false, released: [{ model: 'whisper', mb: 5000 }], resident_mb: { before: 10_300, after: 990 } };
  const { baseUrl, received } = await fakeEngine({
    'POST /api/processing-queue/ab12/retry': PLAN,
    'GET /api/memory': { resident_mb: null, loaded: ['whisper'], working: false },
    'POST /api/memory/release': released,
  });
  const engine = createEngineClient({ baseUrl, log: null });
  await engine.retryQueuedSong('ab12', { settings: { lyrics: { source: 'chart' } } });
  await engine.retryQueuedSong('ab12', { settings: { lyrics: { source: 'whisper', model: 'balanced', passage_seconds: 8 } } });
  assert.deepEqual(received.map(({ body }) => JSON.parse(body.toString()).settings.lyrics), [
    { source: 'chart' }, { source: 'whisper', model: 'balanced', passage_seconds: 8 },
  ]);
  assert.deepEqual((await engine.getMemory()).loaded, ['whisper']);
  assert.deepEqual(await engine.releaseMemory(), released);
});
