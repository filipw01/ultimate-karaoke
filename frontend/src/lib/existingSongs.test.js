import { test } from 'node:test';
import assert from 'node:assert/strict';
import { words, findExisting, existingSongs } from './existingSongs.js';

const songs = [
  { artist: 'ABBA', title: 'Honey Honey' },
  { artist: 'ABBA', title: 'Money, Money, Money' },
  { artist: 'Queen', title: 'Don’t Stop Me Now' },
  { artist: 'Mamma Mia! (Movie)', title: 'Honey, Honey!' },
  { artist: 'Beyoncé', title: 'Halo' },
];
const titles = list => list.map(song => `${song.artist} – ${song.title}`);

test('words ignore case, accents and punctuation', () => {
  assert.deepEqual(words('Don’t Stop, BEYONCÉ!'), ['dont', 'stop', 'beyonce']);
});

test('typed words are found in the artist and title', () => {
  assert.deepEqual(titles(findExisting('abba honey', songs)), ['ABBA – Honey Honey']);
  assert.deepEqual(titles(findExisting('dont stop me', songs)), ['Queen – Don’t Stop Me Now']);
  assert.deepEqual(titles(findExisting('beyonce', songs)), ['Beyoncé – Halo']);
});

test('a YouTube-style title with extra words still finds the song, best match first', () => {
  assert.deepEqual(titles(findExisting('ABBA - Honey, Honey (Official Lyric Video)', songs)), ['ABBA – Honey Honey']);
  assert.deepEqual(titles(findExisting('honey honey', songs)).slice(0, 2),
                   ['ABBA – Honey Honey', 'Mamma Mia! (Movie) – Honey, Honey!']);
});

test('no suggestions for very short or noise-only queries, and a limit', () => {
  assert.deepEqual(findExisting('ab', songs), []);
  assert.deepEqual(findExisting('official video', songs), []);
  assert.equal(findExisting('a', Array(10).fill({ artist: 'Adele', title: 'Hello' })).length, 0);
  assert.equal(findExisting('adele', Array(10).fill({ artist: 'Adele', title: 'Hello' }), 3).length, 3);
});

test('projects and library charts in one list, a library chart that is also a project listed once', () => {
  const list = existingSongs({
    sessions: [{ id: 's1', artist: 'ABBA', title: 'Honey Honey' }],
    charts: [{ chart: 'ABBA/Honey Honey.txt', artist: 'abba', title: 'Honey, Honey' },
             { chart: 'Queen/Dont Stop.txt', artist: 'Queen', title: 'Don’t Stop Me Now' }],
  });
  assert.deepEqual(list.map(item => item.key), ['project:s1', 'chart:Queen/Dont Stop.txt']);
});
