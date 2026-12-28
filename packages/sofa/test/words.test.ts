import assert from 'node:assert/strict';
import { test } from 'node:test';
import { lyricsOf, singsVoice, swappedVoices, withSinger } from '../src/library/words.ts';

const [ola, ben] = [{ name: 'Ola' }, { name: 'Ben' }];

test('syllables become lines, each voice of a duet by itself, and what follows E is not sung', () => {
  assert.deepEqual(lyricsOf('#TITLE:x\n#BPM:240\n: 0 4 5 One \n: 6 4 7 two\n- 14\n* 16 4 5 Thr\n: 20 2 5 ~\n: 22 6 3 ee\nE\n: 30 1 1 never'), [['One two', 'Three']]);
  assert.deepEqual(lyricsOf('P1\r\n: 0 4 9 La\r\nP2\r\nF 0 4 9 Lo\r\n: 6 4 -9  lo\r\nE'), [['La'], ['Lo lo']]);
  assert.deepEqual(lyricsOf('#TITLE:x\n'), []);
});

test('a name is pressed on and off; four at most, or as many as there are microphones', () => {
  const both = withSinger(withSinger([], ola), ben);
  assert.deepEqual(both, [{ who: ola }, { who: ben }]);
  assert.deepEqual(withSinger(both, ola), [{ who: ben }]);
  const four = [ola, ben, { name: 'Jan' }, { voice: 3 }].map(who => ({ who }));
  assert.deepEqual(withSinger(four, { name: 'Ewa' }), four);
  const five = withSinger(four, { name: 'Ewa' }, undefined, 5);
  assert.deepEqual(five, [...four, { who: { name: 'Ewa' } }]);
  assert.deepEqual(withSinger(five, { name: 'Leo' }, undefined, 5), five);
});

test('in a duet: a name changes its voice, alone it sings both, and voices swap', () => {
  const one = withSinger([], ola, 0);
  assert.ok(singsVoice(one, ola, 0) && singsVoice(one, ola, 1));
  const two = withSinger(one, ben, 1);
  assert.ok(singsVoice(two, ola, 0) && !singsVoice(two, ola, 1));
  assert.deepEqual(withSinger(two, ben, 0), [{ who: ola, voice: 0 }, { who: ben, voice: 0 }]);
  assert.deepEqual(swappedVoices(two), [{ who: ola, voice: 1 }, { who: ben, voice: 0 }]);
});
