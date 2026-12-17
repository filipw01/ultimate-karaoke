import { test } from 'node:test';
import assert from 'node:assert/strict';
import type { ChartElement } from '@uk/chart';
import { createEngineClient, EngineError } from '../src/index.ts';
import type { EditorNote } from '../src/index.ts';
import { fakeEngine, formOf, json } from './fakeEngine.ts';

// The editor hands its elements to saveEditorState as they are (checked by the compiler)
const asSaved = (elements: ChartElement[]): EditorNote[] => elements;

function collectLog() {
  const lines: string[] = [];
  const write = (...data: unknown[]) => void lines.push(String(data[0]).replace(/http:\S+?\/api/, ''));
  return { lines, log: { log: write, error: write } };
}

test('a request without a body, its answer and the log', async () => {
  const { baseUrl, received } = await fakeEngine({ 'GET /api/health': { status: 'ok', version: 'dev' } });
  const { lines, log } = collectLog();
  const health = await createEngineClient({ baseUrl, log }).checkHealth();

  assert.equal(health.version, 'dev');
  assert.equal(received[0]!.headers['content-type'], undefined);
  assert.equal(received[0]!.body, '');
  assert.deepEqual(lines, ['[API] GET /health', '[API] ✅ GET /health']);   // not what it says
});

test('an object goes as JSON', async () => {
  const { baseUrl, received } = await fakeEngine({ 'POST /api/save-editor/ab12': { status: 'ok' } });
  const notes = asSaved([{ id: 1, type: 'break', startBeat: 8 }]);
  await createEngineClient({ baseUrl, log: null })
    .saveEditorState('ab12', notes, 300, 1200, [{ key: 'YEAR', value: '1999' }]);

  assert.equal(received[0]!.headers['content-type'], 'application/json');
  assert.deepEqual(JSON.parse(received[0]!.body), {
    notes: [{ id: 1, type: 'break', startBeat: 8 }],
    bpm: 300,
    gap_ms: 1200,
    extra_headers: [{ key: 'YEAR', value: '1999' }],
    cleanup_segments: [],
  });
});

test('another full mix: the song keeps its name only when asked to', async () => {
  const { baseUrl, received } = await fakeEngine({ 'POST /api/upload-mix/ab12': {} });
  const engine = createEngineClient({ baseUrl, log: null });
  const file = new File(['RIFF'], 'mix.wav', { type: 'audio/wav' });
  await engine.uploadMixAudio('ab12', file);
  await engine.uploadMixAudio('ab12', file, null, true);

  const audio = ['mix.wav', 'audio/wav', 'RIFF'];
  assert.deepEqual(await Promise.all(received.map(formOf)), [{ audio }, { audio, keep_names: 'true' }]);
});

test('a form goes as multipart, without the fields that have no value', async () => {
  const { baseUrl, received } = await fakeEngine({
    'POST /api/import': {},
    'PATCH /api/session/ab12/metadata': {},
    'POST /api/edit-vocal/ab12': {},
    'POST /api/save-mic-trail/ab12': {},
  });
  const engine = createEngineClient({ baseUrl, log: null });
  await engine.importUltrastar(new File(['#TITLE:Zażółć'], 'żółć.txt', { type: 'text/plain' }));
  await engine.updateMetadata('ab12', 'Artist', 'Title', undefined, null);
  await engine.editVocal('ab12', {
    op: 'splice', start_ms: 0, end_ms: 1500.5, recording: new Blob(['sound'], { type: 'audio/mp4' }),
  });
  await engine.editVocal('ab12', { op: 'splice', start_ms: 0, end_ms: 10, recording: new Blob(['sound'], { type: 'audio/wav' }) });
  await engine.editVocal('ab12', { op: 'create' });
  await engine.saveMicTrail('ab12', { samples: [1] }, new Blob(['sound'], { type: 'audio/webm' }));

  assert.match(received[0]!.headers['content-type']!, /^multipart\/form-data; boundary=/);
  assert.deepEqual(await Promise.all(received.map(formOf)), [
    { txt_file: ['żółć.txt', 'text/plain', '#TITLE:Zażółć'] },
    { artist: 'Artist', title: 'Title', language2: '' },
    { op: 'splice', start_ms: '0', end_ms: '1500.5', recording: ['recording.mp4', 'audio/mp4', 'sound'] },
    { op: 'splice', start_ms: '0', end_ms: '10', recording: ['recording.wav', 'audio/wav', 'sound'] },
    { op: 'create' },
    { trail: '{"samples":[1]}', audio: ['mic-recording.webm', 'audio/webm', 'sound'] },
  ]);
});

test("an error has the engine's explanation", async () => {
  const { baseUrl } = await fakeEngine({
    'POST /api/new-session': (_, response) => json(response, 400, { status: 'error', message: 'Short', detail: 'Long' }),
    'GET /api/sessions': (_, response) => json(response, 500, { status: 'error', message: 'Only a message', detail: '' }),
    'GET /api/storage-info': (_, response) => void response.writeHead(502).end('<html>'),
  });
  const { lines, log } = collectLog();
  const engine = createEngineClient({ baseUrl, log });

  await assert.rejects(engine.newSession(), (error) => {
    assert.ok(error instanceof EngineError);
    assert.deepEqual([error.status, error.detail, error.message], [400, 'Long', 'API error 400: Long']);
    return true;
  });
  await assert.rejects(engine.listSessions(), { message: 'API error 500: Only a message' });
  await assert.rejects(engine.getStorageInfo(), { message: 'API error 502: Bad Gateway' });
  assert.equal(lines[1], '[API] ❌ POST /new-session → 400: Long');
});

test("an error about a request's fields is readable", async () => {
  const missing = (...loc: (string | number)[]) => ({ type: 'missing', loc, msg: 'Field required', input: null });
  const { baseUrl } = await fakeEngine({
    'POST /api/lyrics/ab12': (_, response) => json(response, 422, {
      detail: [missing('body', 'artist'), missing('body', 'lines', 0, 'text'), { loc: ['body'], msg: 'Invalid JSON' }],
    }),
  });
  await assert.rejects(createEngineClient({ baseUrl, log: null }).submitLyrics('ab12', '', '', '', ''),
    { status: 422, detail: 'artist: Field required; lines.0.text: Field required; body: Invalid JSON' });
});

test('a silent request logs nothing', async () => {
  const { baseUrl } = await fakeEngine({ 'GET /api/processing-queue': { items: [] } });
  const { lines, log } = collectLog();
  const engine = createEngineClient({ baseUrl, log });
  await engine.getProcessingQueue();
  await assert.rejects(engine.getSongSettings(), { status: 404 });
  assert.deepEqual(lines, []);
});

test('a request can be aborted', async () => {
  const { baseUrl } = await fakeEngine({ 'POST /api/youtube/search': () => { /* never answers */ } });
  const controller = new AbortController();
  const search = createEngineClient({ baseUrl, log: null }).searchYouTube('song', controller.signal);
  setTimeout(() => controller.abort(), 20);
  await assert.rejects(search, { name: 'AbortError' });
});

test('an engine that is not there fails as fetch does', async () => {
  const { baseUrl, close } = await fakeEngine({});
  await close();
  await assert.rejects(createEngineClient({ baseUrl, log: null }).checkHealth(), TypeError);
});

test('cancelling never fails', async () => {
  const { baseUrl, received } = await fakeEngine({});
  const engine = createEngineClient({ baseUrl, log: null });
  await engine.cancelGeneration('ab12');
  await engine.cancelTranscribe('ab12');
  await engine.cancelExtractVocals('ab12');
  assert.deepEqual(received.map(({ path }) => path),
    ['/api/cancel/ab12', '/api/cancel-transcribe/ab12', '/api/cancel-extract/ab12']);
});

test('queries are encoded', async () => {
  const { baseUrl, received } = await fakeEngine({
    'GET /api/lyrics-search/none': {}, 'POST /api/sessions/ab12/backup': {},
  });
  const engine = createEngineClient({ baseUrl, log: null });
  await engine.searchLyricsOnline(null, 'Simon & Garfunkel', 'Ó?');
  await engine.createBackup('ab12', { auto: true });
  await engine.createBackup('ab12');
  assert.deepEqual(received.map(({ path }) => path), [
    '/api/lyrics-search/none?artist=Simon+%26+Garfunkel&title=%C3%93%3F',
    '/api/sessions/ab12/backup?auto=true',
    '/api/sessions/ab12/backup',
  ]);
});

test('the kept versions of a library chart, and one put back', async () => {
  const kept = { originals: [{ copy: '2.txt', time: 1797480000, bytes: 1234, current: true }], session_id: null };
  const { baseUrl, received } = await fakeEngine({
    'GET /api/song-library/originals': kept, 'POST /api/song-library/originals/restore': { status: 'ok', ...kept },
  });
  const engine = createEngineClient({ baseUrl, log: null });
  assert.deepEqual(await engine.listLibraryOriginals('/music/songs & more', 'Queen/A+B #1.txt'), kept);
  await engine.restoreLibraryOriginal('/music', 'Queen/A.txt', '2.txt');
  const asked = new URL(received[0]!.path, baseUrl).searchParams;
  assert.deepEqual([asked.get('folder'), asked.get('chart')], ['/music/songs & more', 'Queen/A+B #1.txt']);
  assert.deepEqual(JSON.parse(received[1]!.body), { folder: '/music', chart: 'Queen/A.txt', copy: '2.txt' });
});

test('addresses: audio and previews from the media address, downloads from the API', async () => {
  const { baseUrl } = await fakeEngine({ 'POST /api/youtube/preview': { src: '/youtube/preview/xyz' } });
  const engine = createEngineClient({ baseUrl, mediaBaseUrl: '/media', log: null });
  assert.equal(engine.getAudioUrl('ab12', 'edited'), '/media/preview-audio/ab12/edited');
  assert.equal(await engine.previewYouTube('https://youtu.be/xyz'), '/media/youtube/preview/xyz');
  assert.equal(engine.getExportAudioUrl('ab12', 'vocals', 'ogg'), `${baseUrl}/export-audio/ab12/vocals?audio_format=ogg`);
  assert.equal(createEngineClient({ baseUrl, log: null }).getAudioUrl('ab12', 'vocals'), `${baseUrl}/preview-audio/ab12/vocals`);
});

test("an audio file's bytes", async () => {
  const { baseUrl } = await fakeEngine({
    'GET /api/preview-audio/ab12/vocals': (_, response) => void response.end('RIFF'),
  });
  const engine = createEngineClient({ baseUrl, log: null });
  const bytes = await engine.downloadAudio(engine.getAudioUrl('ab12', 'vocals'));
  assert.equal(Buffer.from(bytes).toString(), 'RIFF');
});

test('what is downloaded: all of it, or for one song', async () => {
  const { baseUrl, received } = await fakeEngine({ 'GET /api/setup/downloads': { downloads: [] } });
  const engine = createEngineClient({ baseUrl, log: null });
  assert.deepEqual(await engine.getDownloads(), { downloads: [] });
  await engine.getDownloads({ language: 'pl', language2: '', lyrics: 'whisper', model: 'fast', youtube: true });
  await engine.getDownloads({ language: 'en', youtube: false });
  assert.deepEqual(received.map(({ path }) => path.replace('/api/setup/downloads', '')), [
    '', '?language=pl&lyrics=whisper&model=fast&youtube=true', '?language=en',
  ]);
});
