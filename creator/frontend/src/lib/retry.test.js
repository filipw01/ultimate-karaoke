import test from 'node:test';
import assert from 'node:assert/strict';
import { initialValues, planText, retryRequest, startStep } from './retry.js';

const item = (failed, settings = {}) => ({
  artist: 'Singer', title: 'Song',
  steps: ['download', 'separate', 'lyrics', 'tempo', 'pitch', 'align', 'notes', 'write'].map((step, i, all) => ({
    step, settings: settings[step] || {},
    state: !failed || i < all.indexOf(failed) ? 'done' : step === failed ? 'failed' : 'waiting',
  })),
});

test('a retry starts at the step that failed, and at the alignment of a finished song', () => {
  assert.equal(startStep(item('lyrics')), 'lyrics');
  assert.equal(startStep(item()), 'align');
});

test('lyrics that were not found are pasted', () => {
  const song = item('lyrics', { lyrics: { source: 'lrclib' } });
  const values = initialValues(song, 'lyrics');
  assert.equal(values.source, 'text');
  assert.deepEqual(retryRequest(song, 'lyrics', values, { text: 'la la' }),
    { from_step: 'lyrics', settings: { lyrics: { source: 'text', text: 'la la' } } });
});

test('a song without a name asks for it and searches again', () => {
  const song = { ...item('lyrics', { lyrics: { source: 'lrclib' } }), artist: null, title: null };
  const values = initialValues(song, 'lyrics');
  assert.equal(values.source, 'lrclib');
  assert.deepEqual(retryRequest(song, 'lyrics', values, { artist: ' Singer ', title: 'Song' }),
    { from_step: 'lyrics', settings: {}, artist: 'Singer', title: 'Song' });
});

test('only what was changed becomes a setting of the song', () => {
  const song = item(null, { align: { engine: 'ctc' } });
  assert.deepEqual(retryRequest(song, 'align', initialValues(song, 'align')), { from_step: 'align', settings: {} });
  assert.deepEqual(retryRequest(song, 'align', { engine: 'legacy' }, { replaceDone: true }),
    { from_step: 'align', settings: { align: { engine: 'legacy' } }, replace_done: true });
  const whispered = item(null, { lyrics: { source: 'whisper', model: 'fast' } });
  assert.deepEqual(retryRequest(whispered, 'lyrics', { source: 'whisper', model: 'large-v3' }).settings,
    { lyrics: { source: 'whisper', model: 'large-v3' } });
  assert.deepEqual(retryRequest(whispered, 'lyrics', { source: 'lrclib', model: 'large-v3' }).settings, { lyrics: { source: 'lrclib' } });
  const short = item(null, { lyrics: { source: 'whisper', model: 'fast', passage_seconds: 8 } });
  assert.deepEqual(retryRequest(short, 'lyrics', initialValues(short, 'lyrics')).settings, {});
  assert.deepEqual(retryRequest(whispered, 'lyrics', { source: 'whisper', model: 'fast', passage_seconds: 8 }).settings,
    { lyrics: { source: 'whisper', model: 'fast', passage_seconds: 8 } });
  assert.deepEqual(retryRequest(short, 'lyrics', { source: 'whisper', model: 'fast', passage_seconds: null }).settings,
    { lyrics: { source: 'whisper', model: 'fast' } });
  assert.deepEqual(retryRequest(short, 'lyrics', { source: 'whisper', model: 'balanced', passage_seconds: 8 }).settings,
    { lyrics: { source: 'whisper', model: 'balanced', passage_seconds: 8 } });
  assert.deepEqual(retryRequest(short, 'lyrics', { source: 'chart', model: 'fast', passage_seconds: 8 }).settings, { lyrics: { source: 'chart' } });
  assert.deepEqual(retryRequest(song, 'tempo', {}), { from_step: 'tempo', settings: {} });
});

test('the plan in words', () => {
  assert.deepEqual(planText({ rerun: ['align', 'notes'], reused: ['separate'] }), { rerun: 'Align lyrics, Notes', reused: 'Separate vocals' });
});
