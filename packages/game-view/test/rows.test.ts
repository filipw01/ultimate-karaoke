import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { rowPlan } from '../src/rows.ts';
import type { RowPlan } from '../src/rows.ts';

/** Singers are counted from 1, voices too. `above` and `below`: the upper rows and the lower ones from the top, each left to right. */
interface Case { singers: number; voices: number[] | null; above: number[][]; below: number[][] }
const cases = JSON.parse(readFileSync(new URL('./rows-cases.json', import.meta.url), 'utf8')) as Case[];

const rowsOf = ({ places, rows }: RowPlan): number[][] => Array.from({ length: rows }, (_, row) =>
  places.flatMap((p, i) => (p.row === row ? [{ i: i + 1, column: p.column }] : [])).sort((a, b) => a.column - b.column).map(p => p.i));
const voicesOf = (c: Case) => c.voices?.map(v => v - 1) ?? Array.from({ length: c.singers }, () => null);
/** Every way of one to eight singers to sing two voices. */
function* everyone() {
  for (let n = 1; n <= 8; n++) for (let bits = 0; bits < 2 ** n; bits++) yield Array.from({ length: n }, (_, i) => (bits >> i) & 1);
}

test('everyone stands where the table says', () => {
  for (const c of cases) {
    const plan = rowPlan(voicesOf(c)), rows = rowsOf(plan), name = JSON.stringify(c);
    assert.deepEqual([rows.slice(0, plan.above), rows.slice(plan.above)], [c.above, c.below], name);
    for (const row of rows) for (const singer of row) assert.equal(plan.places[singer - 1]!.of, row.length, name);
  }
});

test('the table has every number of singers and every split of two voices', () => {
  const splits = new Set(cases.map(c => `${c.singers} ${c.voices?.filter(v => v === 1).length ?? 'solo'}`));
  for (let n = 1; n <= 8; n++) {
    assert.ok(splits.has(`${n} solo`), `${n} solo`);
    for (let first = 0; first <= n; first++) assert.ok(splits.has(`${n} ${first}`), `${n}, ${first} on the first voice`);
  }
});

test('whoever sings what: at most four rows, and nobody twice', () => {
  for (const voices of everyone()) {
    const plan = rowPlan(voices);
    assert.ok(plan.rows <= 4, `${voices}`);
    assert.equal(new Set(plan.places.map(p => `${p.row} ${p.column}`)).size, voices.length, `${voices}`);
  }
});

test('with both voices sung nobody stands on the other side, and each keeps the order of the microphones', () => {
  for (const voices of everyone()) {
    const plan = rowPlan(voices), both = new Set(voices).size === 2;
    assert.equal(plan.apart, both, `${voices}`);
    if (!both) continue;
    for (const [i, { row }] of plan.places.entries()) assert.equal(row < plan.above, voices[i] === 0, `${voices}`);
    for (const voice of [0, 1]) {
      const read = rowsOf(plan).flat().filter(i => voices[i - 1] === voice);
      assert.deepEqual(read, read.toSorted((a, b) => a - b), `${voices}`);
    }
  }
});

test('up to four singers no two stand side by side', () => {
  for (const voices of everyone()) if (voices.length <= 4) assert.ok(rowPlan(voices).places.every(place => place.of === 1), `${voices}`);
});

test('a voice\'s rows, counted from its words, with one singer on the other voice', () => {
  const fromWords = (count: number) => {
    const plan = rowPlan([...Array<number>(count).fill(0), 1]);
    return rowsOf(plan).slice(0, plan.above).map(row => row.length);
  };
  assert.deepEqual([1, 2, 3, 4, 5, 6, 7].map(fromWords), [[1], [1, 1], [1, 1, 1], [2, 2], [3, 2], [3, 3], [3, 2, 2]]);
  // The second voice's words are at the bottom: the same rows, the other way up
  const lower = rowPlan([0, 1, 1, 1, 1, 1, 1, 1]);
  assert.deepEqual(rowsOf(lower), [[1], [2, 3], [4, 5], [6, 7, 8]]);
});
