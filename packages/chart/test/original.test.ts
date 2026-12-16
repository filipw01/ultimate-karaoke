// Random charts through the Creator Tool's JavaScript and through this package: everything that wasn't changed on purpose
// gives the same. The deliberate differences (README) are applied to the original's side here. Goes when the originals go.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { existsSync } from 'node:fs';
import * as port from '../src/index.ts';
import type { ChartElement, Singer } from '../src/index.ts';

const ORIGINALS = new URL('../../../creator/frontend/src/lib/', import.meta.url);
const ROUNDS = 1000;

let seed = 1;
const random = () => (seed = (seed * 1103515245 + 12345) & 0x7fffffff) / 0x80000000;
const int = (min: number, max: number) => min + Math.floor(random() * (max - min + 1));
const pick = <T>(list: readonly T[]): T => list[int(0, list.length - 1)]!;
const times = <T>(max: number, make: (index: number) => T) => Array.from({ length: int(0, max) }, (_, i) => make(i));

const randomLine = () => pick([
  () => pick([':', ':', '*', 'R', 'G', 'F', 'R:', 'F:', 'G:']) + pick([' ', ' ', '  ', '\t', ''])
    + `${int(-20, 200)} ${int(0, 12)} ${int(-10, 80)}` + pick([' ', ' ', '\t', '']) + pick(['la', 'la ', ' la', '~', '', 'é-', 'a b']),
  () => `- ${int(-10, 200)}`,
  () => `- ${int(0, 200)} ${int(0, 200)}`,
  () => pick(['-', '---', '', 'P1', 'P2', 'P 1', 'P3', 'P4', 'junk', 'F', '#X:1', '  : 1 2 3 a']),
  () => pick(['E', 'End', 'P1', 'P2']),
  () => `#${pick(['P1', 'P2', 'VIDEO', 'DUETSINGERP1', 'TITLE', 'BPM', 'a b', 'tags'])}:${pick(['Ann', 'v=x,p1=A,p2=B=C', ' x ', '', ',p1'])}`,
])();

/** The chart written so that the original reads what this package reads. */
function readableForOriginal(chart: string): string {
  const lines = chart.split(/\r\n|\r|\n/);
  const end = lines.findIndex(line => line.trim() === 'E');
  return (end < 0 ? lines : lines.slice(0, end))
    .filter(line => !/^\s*-+\s*$/.test(line))
    .map(line => line.replace(/^(\s*)(:|[*FRG]:?)\s*(-?\d+\s+\d+\s+-?\d+)(?:[ \t](.*))?$/,
      (_, indent: string, type: string, numbers: string, text = '') => `${indent}${type[0]} ${numbers} ${text}`))
    .join('\n');
}

/** Without what the original adds to notes and breaks by accident, and Sets as lists. */
const plain = (value: unknown): unknown => JSON.parse(JSON.stringify(value, (_, v) => {
  if (v instanceof Set) return [...v];
  if (v && typeof v === 'object' && 'syllable' in v && v.endBeat === null) return { ...v, endBeat: undefined };
  return v;
}));

test('random charts give the same as in the original JavaScript', { skip: !existsSync(ORIGINALS) && 'the originals are gone' }, async (t) => {
  t.mock.method(console, 'log', () => {});
  const original = Object.assign({}, ...await Promise.all(
    ['ultrastar', 'duet', 'regrid', 'chartChecks', 'songTags', 'pitchUtils', 'editorTools']
      .map(name => import(new URL(`${name}.js`, ORIGINALS).href)))) as Record<string, (...args: unknown[]) => any>;
  const ported = port as unknown as typeof original;
  assert.deepEqual(Object.keys(original).filter(name => !(name in ported)), []);

  /** Calls both with the same arguments and compares. */
  const same = (name: string, ...args: unknown[]) => {
    const result = ported[name]!(...args);
    assert.deepEqual(plain(result), plain(original[name]!(...args)), `${name} ${JSON.stringify(args)}`);
    return result;
  };

  for (let round = 0; round < ROUNDS; round++) {
    const chart = times(30, randomLine).join(pick(['\n', '\r\n', '\r']));
    const notes = port.parseUltrastar(chart);
    assert.deepEqual(plain(notes), plain(original['parseUltrastar']!(readableForOriginal(chart))), JSON.stringify(chart));
    same('singerNames', same('chartHeaders', chart));
    const isDuet = same('isDuet', chart);
    same('notesToUltrastar', notes);
    same('cleanSyllable', chart);
    compareChecks(notes);
    compareDuet(notes);
    compareRegrid(notes, isDuet);
    compareTags();
    comparePitch();
  }

  function compareChecks(notes: ChartElement[]) {
    const { list } = same('chartProblems', notes);
    same('describeProblems', list);
    for (const { id } of notes.slice(0, 3)) same('problemTextOf', list, id);
  }

  function compareDuet(notes: ChartElement[]) {
    const ids = new Set(notes.filter(() => random() < 0.3).map(n => n.id));
    const singer = pick<Singer>([1, 2]);
    for (const name of ['clashes', 'moveTo', 'only']) same(name, notes, ids, singer);
    same('link', notes, ids);
    same('unlink', notes, ids, 900);
    same('makeDuet', notes);
    same('unmakeDuet', notes, singer);
    same('newBreakSinger', notes, int(0, 200), singer);
    if (notes.length) same('setBreakSinger', notes, pick(notes).id, pick([1, 2, 'both']));
    same('notesOf', notes, singer);
    same('keptOnReplace', notes, (n: ChartElement) => n.startBeat > 50 && n.startBeat < 120, singer);
    same('laneStretches', notes);
    same('laneStretches', notes, singer);
    same('byActiveSinger', notes, singer);
  }

  function compareRegrid(notes: ChartElement[], isDuet: boolean) {
    const from = { bpm: int(100, 800) + random(), gapMs: int(0, 20000) };
    const to = pick([{ ...from, gapMs: int(0, 20000) }, { ...from, bpm: int(100, 800) }]);
    const snap = pick([undefined, (beat: number) => Math.round(beat / 4) * 4]);
    same('regridNotes', notes, from, to, snap);
    const count = Math.max(0, notes.filter(port.isNote).length + pick([0, 0, 0, 1, -1]));
    const timings = Array.from({ length: count }, (_, i) => ({
      syllable: `s${i}`, line_index: Math.floor(i / 3), start: i, end: i + 0.5,
      ...(random() < 0.3 ? { is_rap: true, confidence: 0.5 } : {}),
    }));
    same('requantize', notes, timings, from, to, {});
    same('requantize', notes, timings, from, to, { bpmChanged: to.bpm !== from.bpm, isDuet, ...(snap ? { snap } : {}) });
  }

  function compareTags() {
    const tags = times(6, () => pick(['Draft', 'draft', ' Party', 'party', 'Love  Songs', 'X​', '', 'Ärger', 'ärger']));
    const header = tags.join(pick([',', ', ']));
    same('splitTags', tags);
    same('songStatus', header);
    same('tagsHeader', tags, random() < 0.5);
    same('addTags', tags, header);
    same('removeTag', tags, 'PARTY');
    same('knownTags', [tags, tags]);
    same('tagSuggestions', tags, ['party'], 'l');
  }

  function comparePitch() {
    const randomNotes = () => times(10, id => ({
      id, startBeat: int(0, 60) + pick([0, 0, 0.5, 0.3]), duration: int(1, 12) + pick([0, 0.4]), pitch: int(58, 68), syllable: 'x',
    }));
    const frames = times(60, () => ({ beat: random() * 60, pitch: 60 + Math.round(Math.sin(random() * 3) * 5) }));
    const [placeholders, fixed, gap] = [randomNotes(), randomNotes(), random() * 2];
    same('medianPitch', frames.map(f => f.pitch));
    same('groupPitchFrames', frames);
    same('buildPitchSplitGroups', frames, 5, 50, gap);

    // Changed on purpose: the given notes stay as they were, parts have their own ids, none ends after its placeholder
    const before = structuredClone(placeholders);
    const merged = port.mergePlaceholderNotes(placeholders);
    assert.deepEqual(placeholders, before);
    assert.deepEqual(merged, original['mergePlaceholderNotes']!(structuredClone(placeholders)));

    const withoutIds = (notes: { id: number }[]) => notes.map(({ id: _, ...rest }) => rest);
    const uniqueIds = (notes: { id: number }[]) => assert.equal(new Set(notes.map(n => n.id)).size, notes.length);
    const { trimmed, nextId: _, ...counts } = port.trimPlaceholdersAgainstNotes(placeholders, fixed, 100);
    const { trimmed: trimmedBefore, ...countsBefore } = original['trimPlaceholdersAgainstNotes']!(placeholders, fixed);
    assert.deepEqual([withoutIds(trimmed), counts], [withoutIds(trimmedBefore), countsBefore]);
    uniqueIds(trimmed);

    const split = port.splitPlaceholderNotesByPitchRuns(placeholders, frames, 0, 60, gap, 100);
    const splitBefore = original['splitPlaceholderNotesByPitchRuns']!(placeholders, frames, 0, 60, gap);
    const ends = new Map(placeholders.map(n => [n.id, n.startBeat + n.duration]));
    const clipped = splitBefore.notes.map((n: typeof placeholders[number]) => (placeholders.includes(n) ? n
      : { ...n, duration: Math.min(n.duration, Math.floor(ends.get(n.id)!) - n.startBeat) }));
    assert.deepEqual([withoutIds(split.notes), split.split], [withoutIds(clipped), splitBefore.split]);
    uniqueIds(split.notes);
  }
});
