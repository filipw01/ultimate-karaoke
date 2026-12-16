import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createEngineClient } from '../src/index.ts';
import { fakeEngine, json, pause } from './fakeEngine.ts';
import type { Answer } from './fakeEngine.ts';

const PENDING = { status: 'pending', current_status: 'generating', progress: { step: 'pitch', percent: 30 } };

/** An engine whose generation gives these results one after another, then the last one again. A number is an error status. */
async function generation(...results: (object | number)[]) {
  let asked = 0;
  const result: Answer = (_, response) => {
    const next = results[Math.min(asked++, results.length - 1)]!;
    if (typeof next === 'number') json(response, next, { detail: 'No' });
    else json(response, 200, next);
  };
  const fake = await fakeEngine({
    'POST /api/generate/start/ab12': { status: 'started' },
    'GET /api/generate/result/ab12': result,
  });
  return { ...fake, engine: createEngineClient({ baseUrl: fake.baseUrl, log: null, pollIntervalMs: 30 }) };
}

test('polls until the chart is finished and reports each status', async () => {
  const { engine, received } = await generation(
    { status: 'pending', current_status: 'generating', progress: null },
    PENDING,
    { status: 'ok', session_id: 'ab12', bpm: 300 },
  );
  const statuses: unknown[] = [];
  const chart = await engine.pollGenerate('ab12', (status, progress) => statuses.push([status, progress]), null, true);

  assert.deepEqual(chart, { status: 'ok', session_id: 'ab12', bpm: 300, type: 'done' });
  assert.deepEqual(statuses, [['generating', null], ['generating', { step: 'pitch', percent: 30 }], ['ok', null]]);
  assert.equal(received[0]!.path, '/api/generate/start/ab12?use_cleaned=true');
  const asked = received.length;
  await pause(100);
  assert.equal(received.length, asked, 'no more questions after the result');
});

test('rejects when the generation failed or was cancelled', async () => {
  const failed = await generation({ status: 'error', current_status: 'generation_failed', message: 'No lyrics' });
  await assert.rejects(failed.engine.pollGenerate('ab12'), { message: 'No lyrics' });
  const cancelled = await generation(PENDING, { status: 'cancelled', current_status: 'cancelled' });
  await assert.rejects(cancelled.engine.pollGenerate('ab12'), { name: 'AbortError' });
});

test('keeps asking after a failed request', async () => {
  const { engine } = await generation(500, 404, { status: 'ok', session_id: 'ab12' });
  assert.equal((await engine.pollGenerate('ab12')).type, 'done');
});

test('stops asking when aborted', async () => {
  const { engine, received } = await generation(PENDING);
  const controller = new AbortController();
  await assert.rejects(engine.pollGenerate('ab12', () => controller.abort(), controller.signal), { name: 'AbortError' });
  const asked = received.length;
  await pause(100);
  assert.equal(received.length, asked);
});

test("a generation that can't start fails at once", async () => {
  const { baseUrl } = await fakeEngine({});
  await assert.rejects(createEngineClient({ baseUrl, log: null }).pollGenerate('ab12'), { status: 404 });
});
