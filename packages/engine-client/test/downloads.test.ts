import { test } from 'node:test';
import assert from 'node:assert/strict';
import { EngineError, createEngineClient } from '../src/index.ts';
import type { DownloadEvent } from '../src/index.ts';
import { fakeEngine, json, stream, until } from './fakeEngine.ts';

const MODEL = {
  id: 'words-pl', name: 'Word model (Polish)', used_for: 'word times', source: 'huggingface.co', bytes: 1_262_097_815, licence: 'Apache-2.0',
  non_commercial: false, in_setup: false, installed: false,
};
const client = (baseUrl: string) => createEngineClient({ baseUrl, log: null });

test('a request that needs a download first says which', async () => {
  const { baseUrl } = await fakeEngine({
    'POST /api/segment-preview/ab12': (_, response) => json(response, 409, { status: 'error', message: 'Something', detail: 'To go on …', downloads: [MODEL] }),
    'POST /api/new-session': (_, response) => json(response, 409, { detail: 'Busy' }),
  });
  const engine = client(baseUrl);
  const segment = { start_ms: 0, end_ms: 1000, language: 'pl', audio_source: 'vocals', source_type: 'loop' } as const;
  await assert.rejects(engine.previewSegment('ab12', segment), { status: 409, detail: 'To go on …', downloads: [MODEL] });
  await assert.rejects(engine.newSession(), { status: 409, downloads: [] });
});

test('so does a stream that is followed as a promise', async () => {
  const { baseUrl } = await fakeEngine({
    'GET /api/transcribe-stream/ab12': stream([{ phase: 'loading', message: '' }, { phase: 'error', message: 'To go on …', downloads: [MODEL] }]),
    'GET /api/transcribe-stream/cd34': stream([{ phase: 'error', message: 'No voice' }]),
  });
  const engine = client(baseUrl);
  await assert.rejects(engine.transcribeAudio('ab12', 'pl'), (error) => error instanceof EngineError && error.status === 409 && error.downloads[0]?.id === 'words-pl');
  await assert.rejects(engine.transcribeAudio('cd34', 'pl'), (error) => !(error instanceof EngineError) && (error as Error).message === 'No voice');
});

test('one download is followed to its end', async () => {
  const { baseUrl, received } = await fakeEngine({
    'GET /api/setup/downloads/words-pl': stream([
      { phase: 'download', percent: 40, done: 4, total: 10 }, { phase: 'done', download: { ...MODEL, installed: true } },
    ]),
    'GET /api/setup/downloads/a%2Fb': stream([{ phase: 'download', percent: 1, done: 1, total: 100 }]),
  });
  const engine = client(baseUrl);
  const events: DownloadEvent[] = [];
  engine.streamDownload('words-pl', (event) => events.push(event));
  await until(() => events.length === 2);
  assert.deepEqual(events.map(({ phase }) => phase), ['download', 'done']);
  // Broken off
  engine.streamDownload('a/b', (event) => events.push(event));
  await until(() => events.length === 4);
  assert.deepEqual(events[3], { phase: 'error', message: 'Connection to server lost' });
  assert.equal(received.length, 2);
});

test('what a song needs, without the times of its words', async () => {
  const { baseUrl, received } = await fakeEngine({ 'GET /api/setup/downloads': { downloads: [MODEL] } });
  const engine = client(baseUrl);
  await engine.getDownloads({ language: 'pl', lyrics: 'whisper', word_times: false, youtube: false });
  await engine.getDownloads();
  assert.deepEqual(received.map(({ path }) => path), ['/api/setup/downloads?language=pl&lyrics=whisper&word_times=false', '/api/setup/downloads']);
});
