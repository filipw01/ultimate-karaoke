import assert from 'node:assert/strict';
import { describe, test } from 'node:test';
import {
  linkSingers, makeDuet, makeSolo, moveToSinger, namesOf, noteCounts, onlySinger, renameSingers, setActiveSinger,
  setBreakSinger, singerActions, undo, unlinkSingers,
} from '../src/index.ts';
import { notice, open, select, selected, show, steps } from './helpers.ts';

const solo = open([': 0 4 60 a', '- 5', ': 8 4 60 b'], { headers: ['#YEAR:1999'] });
/** 0: singer 1, 1: both, 2: singer 1 over 3: singer 2; 4: a shared line break. */
const duet = open(['P1', ': 0 4 60 a', ': 10 4 60 both', ': 20 4 60 c', '- 15', 'P2', ': 10 4 60 both', '- 15', ': 22 4 72 d']);
const ids = Object.fromEntries(show(duet).map((line, i) => [line, duet.chart.notes[i]!.id]));
const [own, both, clashing, theirs] = ['a /1', 'both /both', 'c /1', 'd /2'].map(end => ids[show(duet).find(l => l.endsWith(end))!]!);
const line = ids['- 15 /both']!;

describe('making and unmaking', () => {
  test('all notes are sung by both at first; the names are headers', () => {
    const state = makeDuet(setActiveSinger(solo, 2), { p1: 'Ann', p2: 'Bo' });
    assert.deepEqual(show(state), [': 0 4 60 a /both', '- 5 /both', ': 8 4 60 b /both']);
    assert.deepEqual(state.chart.headers, [{ key: 'YEAR', value: '1999' }, { key: 'P1', value: 'Ann' }, { key: 'P2', value: 'Bo' }]);
    assert.deepEqual([state.activeSinger, steps(state), namesOf(state)], [1, 1, { p1: 'Ann', p2: 'Bo' }]);
    assert.deepEqual(undo(state).chart, solo.chart);
  });

  test('other names', () => {
    const state = makeDuet(solo, { p1: 'Ann', p2: 'Bo' });
    assert.deepEqual(namesOf(renameSingers(state, { p1: 'Ann', p2: 'Cy' })), { p1: 'Ann', p2: 'Cy' });
    assert.equal(renameSingers(state, { p1: 'Ann', p2: 'Bo' }), state);
  });

  test('solo again: one singer\'s notes and the linked ones', () => {
    const state = makeSolo(select(duet, theirs!, both!), 1);
    assert.deepEqual(show(state), [': 0 4 60 a', ': 10 4 60 both', '- 15', ': 20 4 60 c']);
    assert.deepEqual([selected(state), state.chart.headers], [[both], []]);
    assert.equal(makeSolo(solo, 1), solo);
  });

  test('counts for the dialogs', () => {
    assert.deepEqual(noteCounts(duet), { 1: 2, 2: 1, both: 1 });
  });
});

describe('whose a note is', () => {
  test('the menu offers what fits all selected notes', () => {
    assert.deepEqual([
      singerActions(select(duet, own!)), singerActions(select(duet, both!)), singerActions(select(duet, own!, both!)),
      singerActions(duet), singerActions(select(solo, 0)),
    ], [{ moveTo: 2 }, { unlink: true }, null, null, null]);
  });

  test('to the other singer, unless they sing there', () => {
    const state = moveToSinger(select(duet, own!), 2);
    assert.ok(show(state).includes(': 0 4 60 a /2'));
    assert.deepEqual([steps(state), selected(state), state.activeSinger], [1, [own], 1]);
    const refused = moveToSinger(select(duet, own!, clashing!), 2);
    assert.deepEqual([refused.notice, refused.chart === duet.chart], [{ code: 'singerBusy', singer: 2 }, true]);
  });

  test('sung by both, unless the other one sings there', () => {
    assert.ok(show(linkSingers(select(duet, own!))).includes(': 0 4 60 a /both'));
    assert.deepEqual(linkSingers(select(duet, theirs!)).notice, { code: 'singerBusy', singer: 1 });
    const linked = select(duet, both!);
    assert.equal(linkSingers(linked), linked);
  });

  test('a linked note as two, or for one singer only', () => {
    const two = unlinkSingers(select(duet, both!));
    assert.deepEqual(show(two).filter(l => l.includes('60 both')), [': 10 4 60 both /1', ': 10 4 60 both /2']);
    assert.equal(new Set(two.chart.notes.map(n => n.id)).size, 6);
    assert.deepEqual(selected(two), [both]);
    const state = select(duet, own!);
    assert.equal(unlinkSingers(state), state);
    assert.ok(show(onlySinger(select(duet, both!), 2)).includes(': 10 4 60 both /2'));
  });
});

describe('whose a line break is', () => {
  test('one singer\'s, or shared', () => {
    const state = setBreakSinger(select(duet, line), 2);
    assert.ok(show(state).includes('- 15 /2'));
    assert.equal(setBreakSinger(state, 2), state);
  });

  test('not inside a note of a singer it is for', () => {
    const inside = open(['P1', ': 0 4 60 a', '- 8', ': 20 4 60 c', 'P2', ': 6 8 72 b']);
    const id = inside.chart.notes.find(n => n.type === 'break')!.id;
    const refused = setBreakSinger(select(inside, id), 'both');
    assert.deepEqual([notice(refused), refused.chart === inside.chart], ['breakInsideNote', true]);
  });

  test('only in a duet', () => {
    const state = select(solo, 1);
    assert.equal(setBreakSinger(state, 1), state);
  });
});
