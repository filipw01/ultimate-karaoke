// Random charts through every function of this package, against results recorded when each had been compared with an
// independent implementation. A function that differs is named; if that was meant, look at what changed, then record again:
//   RECORD=1 node --test test/random-charts.test.ts
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import * as chartPackage from '../src/index.ts';
import type { ChartElement, Singer } from '../src/index.ts';

const RECORDED = new URL('random-charts.json', import.meta.url);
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

/** As it is recorded: Sets as lists; an end that isn't set and one that is null are the same. */
const plain = (value: unknown): string => JSON.stringify(value, (_, v) => {
  if (v instanceof Set) return [...v];
  if (v && typeof v === 'object' && 'syllable' in v && v.endBeat === null) return { ...v, endBeat: undefined };
  return v;
}) ?? 'undefined';

test('random charts give the recorded results', () => {
  const functions = chartPackage as unknown as Record<string, (...args: unknown[]) => any>;
  const hashes = new Map<string, ReturnType<typeof createHash>>();
  const record = (name: string, result: unknown) => {
    if (!hashes.has(name)) hashes.set(name, createHash('sha256'));
    hashes.get(name)!.update(`${plain(result)}\n`);
  };
  const run = (name: string, ...args: unknown[]) => {
    const result = functions[name]!(...args);
    record(name, result);
    return result;
  };

  for (let round = 0; round < ROUNDS; round++) {
    const chart = times(30, randomLine).join(pick(['\n', '\r\n', '\r']));
    const notes: ChartElement[] = run('parseUltrastar', chart);
    run('singerNames', run('chartHeaders', chart));
    const isDuet = run('isDuet', chart);
    run('notesToUltrastar', notes);
    run('cleanSyllable', chart);
    runChecks(notes);
    runDuet(notes);
    runRegrid(notes, isDuet);
    runTags();
    runPitch();
  }

  const results = Object.fromEntries([...hashes].sort(([a], [b]) => (a < b ? -1 : 1)).map(([name, hash]) => [name, hash.digest('hex').slice(0, 16)]));
  if (process.env['RECORD']) writeFileSync(RECORDED, `${JSON.stringify(results, null, 2)}\n`);
  assert.deepEqual(results, JSON.parse(readFileSync(RECORDED, 'utf8')));

  function runChecks(notes: ChartElement[]) {
    const { list } = run('chartProblems', notes);
    run('describeProblems', list);
    for (const { id } of notes.slice(0, 3)) run('problemTextOf', list, id);
  }

  function runDuet(notes: ChartElement[]) {
    const ids = new Set(notes.filter(() => random() < 0.3).map(n => n.id));
    const singer = pick<Singer>([1, 2]);
    for (const name of ['clashes', 'moveTo', 'only']) run(name, notes, ids, singer);
    run('link', notes, ids);
    run('unlink', notes, ids, 900);
    run('makeDuet', notes);
    run('unmakeDuet', notes, singer);
    run('newBreakSinger', notes, int(0, 200), singer);
    if (notes.length) run('setBreakSinger', notes, pick(notes).id, pick([1, 2, 'both']));
    run('notesOf', notes, singer);
    run('keptOnReplace', notes, (n: ChartElement) => n.startBeat > 50 && n.startBeat < 120, singer);
    run('laneStretches', notes);
    run('laneStretches', notes, singer);
    run('byActiveSinger', notes, singer);
  }

  function runRegrid(notes: ChartElement[], isDuet: boolean) {
    const from = { bpm: int(100, 800) + random(), gapMs: int(0, 20000) };
    const to = pick([{ ...from, gapMs: int(0, 20000) }, { ...from, bpm: int(100, 800) }]);
    const snap = pick([undefined, (beat: number) => Math.round(beat / 4) * 4]);
    run('regridNotes', notes, from, to, snap);
    const count = Math.max(0, notes.filter(chartPackage.isNote).length + pick([0, 0, 0, 1, -1]));
    const timings = Array.from({ length: count }, (_, i) => ({
      syllable: `s${i}`, line_index: Math.floor(i / 3), start: i, end: i + 0.5,
      ...(random() < 0.3 ? { is_rap: true, confidence: 0.5 } : {}),
    }));
    run('requantize', notes, timings, from, to, {});
    run('requantize', notes, timings, from, to, { bpmChanged: to.bpm !== from.bpm, isDuet, ...(snap ? { snap } : {}) });
  }

  function runTags() {
    const tags = times(6, () => pick(['Draft', 'draft', ' Party', 'party', 'Love  Songs', 'X​', '', 'Ärger', 'ärger']));
    const header = tags.join(pick([',', ', ']));
    run('splitTags', tags);
    run('songStatus', header);
    run('tagsHeader', tags, random() < 0.5);
    run('addTags', tags, header);
    run('removeTag', tags, 'PARTY');
    run('knownTags', [tags, tags]);
    run('tagSuggestions', tags, ['party'], 'l');
  }

  function runPitch() {
    const randomNotes = () => times(10, id => ({
      id, startBeat: int(0, 60) + pick([0, 0, 0.5, 0.3]), duration: int(1, 12) + pick([0, 0.4]), pitch: int(58, 68), syllable: 'x',
    }));
    const frames = times(60, () => ({ beat: random() * 60, pitch: 60 + Math.round(Math.sin(random() * 3) * 5) }));
    const [placeholders, fixed, gap] = [randomNotes(), randomNotes(), random() * 2];
    run('medianPitch', frames.map(f => f.pitch));
    run('groupPitchFrames', frames);
    run('buildPitchSplitGroups', frames, 5, 50, gap);

    // The given notes stay as they were, parts have their own ids
    const before = structuredClone(placeholders);
    run('mergePlaceholderNotes', placeholders);
    assert.deepEqual(placeholders, before);

    const uniqueIds = (notes: { id: number }[]) => assert.equal(new Set(notes.map(n => n.id)).size, notes.length);
    uniqueIds(run('trimPlaceholdersAgainstNotes', placeholders, fixed, 100).trimmed);
    uniqueIds(run('splitPlaceholderNotesByPitchRuns', placeholders, frames, 0, 60, gap, 100).notes);
  }
});
