import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { rowPlan } from '../src/rows.ts';
import type { RowPlan } from '../src/rows.ts';

/** Singers are counted from 1, voices too. `above` and `below` the words: the rows from the top, each left to right. */
interface Case { singers: number; voices: number[] | null; above: number[][]; below: number[][]; away: number[] }
const cases = JSON.parse(readFileSync(new URL('./rows-cases.json', import.meta.url), 'utf8')) as Case[];

const rowsOf = ({ places, rows }: RowPlan): number[][] => Array.from({ length: rows }, (_, row) =>
  places.flatMap((p, i) => (p.row === row ? [{ i: i + 1, right: p.side === 'right' }] : [])).sort((a, b) => Number(a.right) - Number(b.right)).map(p => p.i));
const voicesOf = (c: Case) => c.voices?.map(v => v - 1) ?? Array.from({ length: c.singers }, () => null);

test('everyone stands where the table says', () => {
  for (const c of cases) {
    const plan = rowPlan(voicesOf(c)), rows = rowsOf(plan), name = JSON.stringify(c);
    assert.deepEqual([rows.slice(0, plan.above), rows.slice(plan.above)], [c.above, c.below], name);
    assert.deepEqual(plan.places.flatMap((p, i) => (p.away ? [i + 1] : [])), c.away, name);
    for (const row of rows) assert.equal(plan.places[row[0]! - 1]!.side, row.length === 1 ? 'full' : 'left', name);
  }
});

test('the table has every number of singers, and every split of two voices from five on', () => {
  const splits = new Set(cases.map(c => `${c.singers} ${c.voices?.filter(v => v === 1).length ?? 'solo'}`));
  for (let n = 1; n <= 8; n++) assert.ok(splits.has(`${n} solo`), `${n} solo`);
  for (let n = 5; n <= 8; n++) for (let first = 0; first <= n; first++) assert.ok(splits.has(`${n} ${first}`), `${n}, ${first} on the first voice`);
});

test('whoever sings what: at most four rows, nobody twice, and at most one away, only of two odd groups of eight', () => {
  for (let n = 5; n <= 8; n++) for (let bits = 0; bits < 2 ** n; bits++) {
    const voices = Array.from({ length: n }, (_, i) => (bits >> i) & 1), plan = rowPlan(voices), first = voices.filter(v => v === 0).length;
    assert.ok(plan.rows <= 4 && plan.above >= 1 && plan.above < plan.rows, `${voices}`);
    assert.equal(new Set(plan.places.map(p => `${p.row} ${p.side}`)).size, n, `${voices}`);
    assert.equal(plan.places.filter(p => p.away).length, n === 8 && [1, 3, 5, 7].includes(first) && first !== 4 ? 1 : 0, `${voices}`);
  }
});
