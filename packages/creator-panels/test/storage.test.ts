import assert from 'node:assert/strict';
import { describe, test } from 'node:test';
import { fillDisk } from '../demo/disk.ts';
import { FakeEngine, hostOf } from '../demo/fakes.ts';
import { fileName, size } from '../src/format.ts';
import { isShared, purposeOf, staysOf } from '../src/storage.ts';

describe('storage', () => {
  test('sizes as people read them', () => {
    const sizes = [12_000, 84_000_000, 999_600_000, 1_640_000_000].map(bytes => size(bytes, 'en'));
    assert.deepEqual(sizes, ['12 kB', '84 MB', '1 GB', '1.6 GB']);
    assert.match(size(1_640_000_000, 'pl'), /^1,6\sGB$/);
    assert.equal(size(-1, 'en'), size(0, 'en'));
    assert.deepEqual([fileName('/a/b.wav'), fileName('C:\\a\\b.wav'), fileName('b.wav')], ['b.wav', 'b.wav', 'b.wav']);
  });

  test('what stays of each song', async () => {
    const engine = new FakeEngine();
    fillDisk(engine);
    const { ask } = hostOf(engine);
    const stays = async (id: string) => staysOf(ask, (await engine.getStorageInfo()).sessions.find(project => project.id === id)!);
    assert.deepEqual(await stays('new'), { kind: 'saved', folder: '/songs/ABBA - Honey', isOld: false });
    assert.deepEqual(await Promise.all(['library', 'only', 'audio'].map(stays)), [{ kind: 'library' }, { kind: 'onlyHere' }, { kind: 'noChart' }]);
  });

  test('the engine\'s names of its models', () => {
    const names: [string, boolean | undefined, string | null][] = [
      ['Demucs (htdemucs vocal separation)', undefined, 'separate'], ['WhisperX (faster-whisper-medium)', undefined, 'hear'],
      ['Alignment model — English (wav2vec2)', true, 'hear'], ['Lyrics aligner + pitch model (Tune Studio aligner, FCPE)', true, 'align'],
      ['Lyrics aligner (original download)', false, 'spare'], ['Pitch model FCPE (original download)', true, 'align'], ['Stock MMS aligner', false, 'spare'],
      ['Note model (GAME)', true, 'notes'], ['Vocal separation (Mel-Band RoFormer)', true, 'separate2'], ['YouTube download tool (yt-dlp)', true, 'youtube'],
      ['JavaScript runtime for yt-dlp (QuickJS)', true, 'youtube'], ['YouTube tool cache', false, 'rebuilt'], ['Something new', true, null],
    ];
    for (const [name, in_use, purpose] of names) assert.equal(purposeOf({ name, path: '', size: 1, present: true, ...(in_use !== undefined && { in_use }) }), purpose, name);
    assert.deepEqual(['/data/models/a', '/cache/a'].map(path => isShared({ name: '', path, size: 1, present: true }, '/data')), [false, true]);
  });
});
