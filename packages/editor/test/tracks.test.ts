import assert from 'node:assert/strict';
import { describe, test } from 'node:test';
import type { Source } from '../src/audio.ts';
import { FOLDED_PX, MUSIC_PX, belowVocals, playedFor, switchesOf, tracksFor } from '../src/tracks.ts';
import type { Sounds, TrackSwitches } from '../src/tracks.ts';

const sounds = (has: Source[], hasMusic = true, vocalSource: Sounds['vocalSource'] = 'vocals'): Sounds => ({ has: new Set(has), hasMusic, vocalSource });
const all = sounds(['original', 'vocals']);
const switches = (text: string): TrackSwitches => ({ muted: text.includes('m'), solo: text.includes('s') });
const played = (vocals: string, music: string, of = all) => playedFor({ vocals: switches(vocals), music: switches(music) }, of);

describe('the vocals and the music as tracks', () => {
  test('mute and solo say what is played', () => {
    const table: [string, string, string][] = [
      ['', '', 'original'], ['s', '', 'vocals'], ['', 's', 'instrumental'], ['m', '', 'instrumental'], ['', 'm', 'vocals'],
      ['m', 'm', 'silence'], ['s', 's', 'original'], ['ms', '', 'silence'], ['m', 's', 'instrumental'], ['s', 'm', 'vocals'],
    ];
    for (const [vocals, music, source] of table) assert.equal(played(vocals, music), source, `vocals ${vocals || '-'}, music ${music || '-'}`);
  });

  test('the edited vocals in place of the vocals', () => {
    assert.equal(played('s', '', sounds(['original', 'vocals', 'edited'], true, 'edited')), 'edited');
  });

  test('what the song does not have is not played, and has no button', () => {
    const noMusic = sounds(['original', 'vocals'], false);
    assert.equal(played('m', '', noMusic), null);
    assert.deepEqual([switchesOf('vocals', noMusic), switchesOf('music', noMusic)], [['solo'], ['muted']]);
    assert.equal(played('', '', sounds(['vocals'], true)), null, 'both, without the whole song');
    for (const one of [sounds(['original'], false), sounds(['vocals'], false), sounds([], false)]) {
      assert.deepEqual([switchesOf('vocals', one), switchesOf('music', one)], [[], []]);
    }
    assert.equal(played('m', 'm', sounds(['original'], false)), 'original', 'one sound is always heard');
  });

  test('a source chosen with its key sets the switches', () => {
    for (const source of ['original', 'vocals'] as const) assert.equal(playedFor(tracksFor(source), all), source);
  });

  test('heights', () => {
    const height = (waveform: number, musicShown: boolean, of = all) => belowVocals(of, { waveform, musicShown });
    assert.deepEqual([height(60, true), height(60, false), height(0, true), height(0, false)], [MUSIC_PX, FOLDED_PX, FOLDED_PX + MUSIC_PX, 2 * FOLDED_PX]);
    assert.equal(height(60, true, sounds(['original'], false)), 0);
  });
});
