import assert from 'node:assert/strict';
import { beforeEach, describe, test } from 'node:test';
import { DOWNLOAD, FakeEngine, askOf } from '../demo/fakes.ts';
import { readChart } from '../src/chart-file.ts';
import { namesOf } from '../src/names.ts';
import { makeSong, openChart, startEmpty, writeEmpty } from '../src/start.ts';
import type { Doing, Song } from '../src/start.ts';

const file = (name: string, content: string | Uint8Array<ArrayBuffer> = 'x') => new File([content], name);
const song: Song = { artist: 'Band', title: 'Song', language: 'pl', language2: '' };
const settled = () => new Promise(done => setTimeout(done));

describe('starting with own files', () => {
  let engine: FakeEngine;
  let stop: AbortController;
  let told: string[];
  const watch = () => ({ signal: stop.signal, progress: (doing: Doing, percent: number | null) => void told.push(percent === null ? doing : `${doing} ${percent}`) });
  beforeEach(() => {
    engine = new FakeEngine();
    stop = new AbortController();
    told = [];
  });

  test('a chart with its audio is opened and saved in the songs folder', async () => {
    const id = await openChart(askOf(engine), file('song.txt'), { mix: { kind: 'file', file: file('mix.mp3') }, vocals: file('voice.wav') }, watch());
    assert.deepEqual(engine.calls, ['importUltrastar song.txt mix.mp3 voice.wav -', `syncSongOutput ${id}`]);
  });

  test('a chart goes into the project of its YouTube sound', async () => {
    engine.projects.set('yt', { mix: 'video' });
    assert.equal(await openChart(askOf(engine), file('song.txt'), { mix: { kind: 'youtube', session: 'yt', name: 'a' }, vocals: null }, watch()), 'yt');
    assert.equal(engine.calls[0], 'importUltrastar song.txt - - yt');
  });

  test('a songs folder that can\'t be written doesn\'t keep it from opening', async () => {
    engine.failures.syncSongOutput = 'no folder';
    assert.equal(await openChart(askOf(engine), file('song.txt'), { mix: null, vocals: file('voice.wav') }, watch()), 'p1');
  });

  test('a chart whose import was stopped leaves nothing', async () => {
    const opened = openChart(askOf(engine), file('song.txt'), { mix: null, vocals: file('voice.wav') }, watch());
    stop.abort();
    await assert.rejects(opened, { name: 'AbortError' });
    assert.equal(engine.projects.size, 0);
  });

  test('own vocals alone: nothing is separated', async () => {
    const id = await makeSong(askOf(engine), { mix: null, vocals: file('voice.wav') }, song, watch());
    assert.deepEqual(engine.calls, [
      'newSession', `uploadCorrectedVocals ${id} voice.wav`,
      `retryQueuedSong ${id} {"from_step":"lyrics","settings":{"lyrics":{"language":"pl"}},"artist":"Band","title":"Song"}`,
    ]);
  });

  test('own vocals with the whole song, and the whole song alone', async () => {
    await makeSong(askOf(engine), { mix: { kind: 'file', file: file('mix.mp3') }, vocals: file('voice.wav') }, { ...song, language2: 'en' }, watch());
    assert.deepEqual(engine.calls.splice(0), [
      'uploadAudio mix.mp3', 'uploadCorrectedVocals p1 voice.wav',
      'retryQueuedSong p1 {"from_step":"lyrics","settings":{"lyrics":{"language":"pl","language2":"en"}},"artist":"Band","title":"Song"}',
    ]);
    await makeSong(askOf(engine), { mix: { kind: 'file', file: file('mix.mp3') }, vocals: null }, song, watch());
    assert.match(engine.calls.at(-1)!, /"from_step":"separate"/);
  });

  test('what fails leaves no project behind, but a download is kept for another try', async () => {
    engine.failures.uploadCorrectedVocals = 'This file has no sound';
    await assert.rejects(makeSong(askOf(engine), { mix: null, vocals: file('voice.txt') }, song, watch()), { detail: 'This file has no sound' });
    assert.equal(engine.projects.size, 0);
    engine.projects.set('yt', { mix: 'video' });
    engine.failures.retryQueuedSong = 'busy';
    await assert.rejects(makeSong(askOf(engine), { mix: { kind: 'youtube', session: 'yt', name: 'a' }, vocals: null }, song, watch()));
    assert.deepEqual([...engine.projects.keys()], ['yt']);
  });

  test('an empty chart has the song\'s names: the engine writes it without them', async () => {
    const id = await startEmpty(askOf(engine), { mix: null, vocals: file('voice.wav') }, song, true, watch());
    assert.deepEqual(engine.calls.slice(2), [`updateMetadata ${id} Band / Song pl -`, `generateEmptyUltrastar ${id}`, `saveEditorState ${id} 0 240 0`]);
    assert.deepEqual(told, ['uploading', 'writing']);
  });

  test('the voice is separated first, after the download it needs', async () => {
    engine.missing = [DOWNLOAD];
    const started = startEmpty(askOf(engine), { mix: { kind: 'file', file: file('mix.mp3') }, vocals: null }, song, true, watch());
    while (!engine.calls.includes('downloaded')) await settled();
    await settled();
    engine.separation!({ phase: 'separating', message: '', percent: 40 });
    engine.separation!({ phase: 'done', message: '' });
    const id = await started;
    assert.equal(engine.projects.get(id)!.vocals, 'separated');
    assert.deepEqual(told, ['uploading', 'separating', 'separating', 'separating 40', 'writing']);
  });

  test('a separation that is stopped ends in the engine too', async () => {
    const started = startEmpty(askOf(engine), { mix: { kind: 'file', file: file('mix.mp3') }, vocals: null }, song, true, watch());
    while (!engine.separation) await settled();
    stop.abort();
    await assert.rejects(started, { name: 'AbortError' });
    assert.deepEqual(engine.calls.slice(1), ['streamExtractVocals p1', 'stopped listening', 'cancelExtractVocals p1', 'deleteSession p1']);
  });

  test('a project that is there already gets an empty chart', async () => {
    engine.projects.set('old', { mix: 'a' });
    await writeEmpty(askOf(engine), 'old', song);
    assert.equal(engine.projects.get('old')!.chart, 'saved');
  });
});

describe('a chart file', () => {
  const notes = '#BPM:300,5\n: 0 4 60 a\nE';
  test('its names, its duet and its video', async () => {
    const read = await readChart(file('a.txt', `#ARTIST:ABBA\n#TITLE:Honey\n#P1:Anna\n#P2:Frida\n#VIDEO:v=dQw4w9WgXcQ,co=x.jpg\n${notes.replace(': 0', 'P1\n: 0')}`));
    assert.deepEqual({ ...read, file: 0 }, { file: 0, artist: 'ABBA', title: 'Honey', duet: { p1: 'Anna', p2: 'Frida' }, video: 'dQw4w9WgXcQ', isGood: true });
  });

  test('a link as #YOUTUBE; a video file is none', async () => {
    assert.equal((await readChart(file('a.txt', `#YOUTUBE:https://youtu.be/dQw4w9WgXcQ\n${notes}`))).video, 'dQw4w9WgXcQ');
    assert.equal((await readChart(file('a.txt', `#VIDEO:song.mp4\n${notes}`))).video, null);
  });

  test('an old encoding', async () => {
    const bytes = Uint8Array.from([...Buffer.from('#TITLE:Beyonc'), 0xe9, ...Buffer.from(`\n${notes}`)]);
    assert.equal((await readChart(file('a.txt', bytes))).title, 'Beyoncé');
  });

  test('what is none', async () => {
    for (const text of ['Hello', '#TITLE:a\n#BPM:300\nE', '#TITLE:a\n: 0 4 60 a\nE']) assert.equal((await readChart(file('a.txt', text))).isGood, false, text);
  });
});

test('names from a file name', () => {
  const names = (name: string) => Object.values(namesOf(name)).join(' / ');
  assert.equal(names('01 - ABBA - Honey, Honey (Official Video).mp3'), 'ABBA / Honey, Honey');
  assert.equal(names('AC_DC - T.N.T. [Vocals].wav'), 'AC DC / T.N.T.');
  assert.equal(names('A-ha – Take On Me.flac'), 'A-ha / Take On Me');
  assert.equal(names('whistle.ogg'), ' / whistle');
  assert.equal(names('Band - Song (Live).mp3'), 'Band / Song (Live)');
});
