import assert from 'node:assert/strict';
import { test } from 'node:test';
import { typedEntry } from '../src/ui/typed.ts';

const NAMES = ['Polski', 'Angielski', 'Łaciński', 'Łotewski', 'Paszto', 'Perski', 'Portugalski', 'Haitian Creole', 'Hausa'];
const typed = (text: string, at = 0) => NAMES[typedEntry(NAMES, at, text)];

test('letters typed together are the beginning of a name', () => {
  assert.deepEqual(['po', 'por', 'pe', 'HAU', 'haitian c'].map(text => typed(text)), ['Polski', 'Portugalski', 'Perski', 'Hausa', 'Haitian Creole']);
  assert.equal(typed('po', 6), 'Portugalski', 'what is there already stays');
  assert.deepEqual([typed('px'), typed('')], [undefined, undefined]);
});

test('one letter, or the same again, goes on to the next and around', () => {
  assert.deepEqual([typed('p'), typed('pp', 4), typed('p', 6)], ['Paszto', 'Perski', 'Polski']);
  assert.equal(typed('p', -1), 'Polski', 'the focus is on none');
});

test('accents do not matter', () => {
  assert.deepEqual([typed('lo'), typed('ło'), typed('la')], ['Łotewski', 'Łotewski', 'Łaciński']);
});
