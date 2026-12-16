import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createEngineClient } from '../src/index.ts';
import type { ExtractionEvent } from '../src/index.ts';
import { fakeEngine, pause, stream, until } from './fakeEngine.ts';
import type { Answer } from './fakeEngine.ts';

const client = (baseUrl: string) => createEngineClient({ baseUrl, log: null });
const LOST = { phase: 'error', message: 'Connection to server lost' };

/** An answer that stays open and tells when the client has closed it. */
function watched(events: (object | string)[]) {
  const state = { closed: false };
  const answer: Answer = (request, response) => {
    response.on('close', () => { state.closed = true; });
    stream(events, { open: true })(request, response);
  };
  return { state, answer };
}

test('events arrive in order, unreadable ones are skipped, stopping ends the stream', async () => {
  const { state, answer } = watched([{ phase: 'loading', message: '' }, 'not JSON', { phase: 'separating', message: '' }]);
  const { baseUrl, received } = await fakeEngine({ 'GET /api/extract-vocals-stream/ab12': answer });
  const events: ExtractionEvent[] = [];
  const stop = client(baseUrl).streamExtractVocals('ab12', (event) => events.push(event), 'roformer');
  await until(() => events.length === 2);
  stop();
  await until(() => state.closed);
  assert.deepEqual(events.map(({ phase }) => phase), ['loading', 'separating']);
  assert.deepEqual(received.map(({ path }) => path), ['/api/extract-vocals-stream/ab12?engine=roformer']);
});

test('a lost connection gives an error event and is not opened again', async () => {
  const { baseUrl, received } = await fakeEngine({
    'GET /api/extract-vocals-stream/ab12': stream([{ phase: 'separating', message: '' }]),
    'GET /api/setup/download': stream([]),
    'GET /api/generate-stream/ab12': stream([]),
  });
  const engine = client(baseUrl);
  const events: unknown[] = [];
  engine.streamExtractVocals('ab12', (event) => events.push(event));
  await until(() => events.length === 2);
  engine.streamSetupDownload((event) => events.push(event));
  await until(() => events.length === 3);
  engine.streamGenerate('ab12', (event) => events.push(event));
  await until(() => events.length === 4);
  await pause(50);
  assert.deepEqual(events.slice(1), [
    LOST,
    { type: 'error', step: '', message: 'Connection lost' },
    { type: 'error', message: 'Connection lost' },
  ]);
  assert.equal(received.length, 3);
});

test('a stream ends with its last event: the server closing it then is no lost connection', async () => {
  const { baseUrl } = await fakeEngine({
    'GET /api/setup/download': stream([
      { type: 'error', step: 'ffmpeg', message: '' }, { type: 'done', step: 'pitch', message: '' }, { type: 'complete' },
    ]),
    'GET /api/extract-vocals-stream/done': stream([{ phase: 'separating', message: '' }, { phase: 'done', message: '' }]),
    'GET /api/extract-vocals-stream/error': stream([{ phase: 'error', message: 'No file' }]),
    'GET /api/extract-vocals-stream/cancelled': stream([{ phase: 'cancelled', message: '' }]),
    'GET /api/generate-stream/done': stream([{ type: 'ping', status: 'generating' }, { type: 'done', status: 'ok' }]),
    'GET /api/generate-stream/error': stream([{ type: 'error', message: 'No lyrics' }]),
    'GET /api/youtube/import-stream':
      stream([{ phase: 'download', message: '', percent: 5 }, { phase: 'done', message: '' }]),
    'GET /api/youtube/video-stream/ab12': stream([{ phase: 'error', message: 'No link' }]),
  });
  const engine = client(baseUrl);
  const ends = async (open: (onEvent: (event: object) => void) => unknown, ...kinds: string[]) => {
    const events: { type?: string; phase?: string }[] = [];
    open((event) => events.push(event));
    await until(() => events.length === kinds.length);
    await pause(30);
    assert.deepEqual(events.map(({ type, phase }) => type ?? phase), kinds);
  };
  // An error in one step of the setup is not its end
  await ends((on) => engine.streamSetupDownload(on), 'error', 'done', 'complete');
  await ends((on) => engine.streamExtractVocals('done', on), 'separating', 'done');
  await ends((on) => engine.streamExtractVocals('error', on), 'error');
  await ends((on) => engine.streamExtractVocals('cancelled', on), 'cancelled');
  await ends((on) => engine.streamGenerate('done', on), 'ping', 'done');
  await ends((on) => engine.streamGenerate('error', on), 'error');
  await ends((on) => engine.streamYouTubeImport('xyz', null, on), 'download', 'done');
  await ends((on) => engine.streamYouTubeVideo('ab12', on), 'error');
});

test('a transcription resolves with its last event', async () => {
  const { baseUrl, received } = await fakeEngine({
    'GET /api/transcribe-stream/ab12': stream([
      { phase: 'loading', message: '' }, { phase: 'heartbeat', message: '' }, { phase: 'done', text: 'la la' },
    ]),
  });
  const { text } = await client(baseUrl).transcribeAudio('ab12', 'pl', null, true, 'accurate');
  assert.equal(text, 'la la');
  assert.equal(received[0]!.path, '/api/transcribe-stream/ab12?language=pl&use_cleaned=true&model_preset=accurate');
});

test('a transcription rejects on an error, a cancellation, a lost connection and an unreadable message', async () => {
  const transcribe = async (event: object | string) => {
    const { baseUrl } = await fakeEngine({ 'GET /api/transcribe-stream/ab12': stream([event]) });
    return client(baseUrl).transcribeAudio('ab12');
  };
  await assert.rejects(transcribe({ phase: 'error', message: 'No vocals' }), { message: 'No vocals' });
  await assert.rejects(transcribe({ phase: 'error', message: '' }), { message: 'Transcription failed' });
  await assert.rejects(transcribe({ phase: 'cancelled', message: '' }), { name: 'AbortError' });
  await assert.rejects(transcribe({ phase: 'loading', message: '' }),
    { message: 'Connection to server lost during transcription' });
  await assert.rejects(transcribe('not JSON'), SyntaxError);
});

test('aborting a transcription closes its stream', async () => {
  const { state, answer } = watched([{ phase: 'transcribing', message: '' }]);
  const { baseUrl, received } = await fakeEngine({ 'GET /api/transcribe-stream/ab12': answer });
  const controller = new AbortController();
  const transcription = client(baseUrl).transcribeAudio('ab12', 'en', controller.signal);
  const rejected = assert.rejects(transcription, { name: 'AbortError' });
  await until(() => received.length === 1);
  controller.abort();
  await rejected;
  await until(() => state.closed);
});

test('a transcription that was aborted before it began is not started', async () => {
  const { baseUrl, received } = await fakeEngine({});
  await assert.rejects(client(baseUrl).transcribeAudio('ab12', 'en', AbortSignal.abort()), { name: 'AbortError' });
  await pause(30);
  assert.equal(received.length, 0);
});

test('a YouTube download reports its progress and resolves with the song', async () => {
  const { baseUrl, received } = await fakeEngine({
    'POST /api/youtube/inspect': { video_id: 'xyz' },
    'GET /api/youtube/import-stream': stream([
      { phase: 'download', message: 'Downloading', percent: 40 },
      { phase: 'convert', message: 'Converting' },
      { phase: 'done', message: '', session_id: 'ab12' },
    ]),
  });
  const progress: unknown[] = [];
  const song = await client(baseUrl).downloadYouTubeAudio('https://youtu.be/xyz', null, new AbortController().signal,
    (message, percent) => progress.push([message, percent]));
  assert.equal(song.session_id, 'ab12');
  assert.deepEqual(progress, [['Downloading', 40], ['Converting', null]]);
  assert.equal(received[1]!.path, '/api/youtube/import-stream?video_id=xyz&session_id=');
});

test('a YouTube download fails with the message of the engine', async () => {
  const { baseUrl } = await fakeEngine({
    'POST /api/youtube/inspect': { video_id: 'xyz' },
    'GET /api/youtube/import-stream': stream([{ phase: 'error', message: 'Private video' }]),
  });
  await assert.rejects(
    client(baseUrl).downloadYouTubeAudio('https://youtu.be/xyz', 'ab12', new AbortController().signal, () => {}),
    { message: 'Private video' },
  );
});

test('aborting a YouTube download closes the stream, which makes the engine stop', async () => {
  const { state, answer } = watched([{ phase: 'download', message: '', percent: 1 }]);
  const { baseUrl } = await fakeEngine({
    'POST /api/youtube/inspect': { video_id: 'xyz' },
    'GET /api/youtube/import-stream': answer,
  });
  const controller = new AbortController();
  const reason = new Error('Other song chosen');
  await assert.rejects(
    client(baseUrl).downloadYouTubeAudio('https://youtu.be/xyz', 'ab12', controller.signal, () => controller.abort(reason)),
    reason,
  );
  await until(() => state.closed);
});
