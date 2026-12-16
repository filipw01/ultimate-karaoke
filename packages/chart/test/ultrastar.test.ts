// Duet charts in the editor's reader and writer; the same cases as creator/backend/tests/unit/test_duet.py.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { parseUltrastar, notesToUltrastar, singerNames, trackMarker, isDuet, duetHeaderLines, chartHeaders, cleanSyllable } from '../src/ultrastar.ts';
import { isNote } from '../src/types.ts';
import type { ChartElement, ElementBody } from '../src/types.ts';

const CHART = `#TITLE:Song
#BPM:300
#GAP:1000
#P1:Anna
#P2:Ben
P1
: 0 4 10 Hel
: 4 4 12 lo
- 10
: 12 4 10 to
: 16 4 10 gether
P2
: 12 4 10 to
: 16 4 5 gether
- 22
: 24 4 7 Hi
E
`;

const brief = (els: ChartElement[]) => els.map(e => e.type === 'break' ? `- ${e.startBeat} ${e.singer}` : `${e.syllable} ${e.pitch} ${e.singer}`);

test('track markers', () => {
  assert.equal(trackMarker('P1'), 1);
  assert.equal(trackMarker('P 2'), 2);
  assert.equal(trackMarker('P3'), 'both');
  assert.equal(trackMarker(': 0 4 10 P1'), null);
  assert.ok(isDuet(CHART));
  assert.ok(!isDuet(': 0 4 10 la\nE'));
});

test('a duet is read as one list, shared notes once as both', () => {
  assert.deepEqual(brief(parseUltrastar(CHART)), [
    'Hel 10 1', 'lo 12 1', '- 10 1', 'to 10 both', 'gether 10 1', 'gether 5 2', '- 22 2', 'Hi 7 2',
  ]);
});

test('and written back as the same two tracks', () => {
  assert.equal(notesToUltrastar(parseUltrastar(CHART)), [
    'P1', ': 0 4 10 Hel', ': 4 4 12 lo', '- 10', ': 12 4 10 to', ': 16 4 10 gether',
    'P2', ': 12 4 10 to', ': 16 4 5 gether', '- 22', ': 24 4 7 Hi',
  ].join('\n'));
});

test('a break without notes of that singer on both sides is left out', () => {
  const notes: ElementBody[] = [
    { startBeat: 0, duration: 4, pitch: 1, syllable: 'a', singer: 1 },
    { type: 'break', startBeat: 6, singer: 'both' },
    { startBeat: 8, duration: 4, pitch: 1, syllable: 'b', singer: 2 },
    { type: 'break', startBeat: 14, singer: 'both' },
    { startBeat: 16, duration: 4, pitch: 1, syllable: 'c', singer: 1 },
  ];
  assert.equal(notesToUltrastar(notes), ['P1', ': 0 4 1 a', '- 6', ': 16 4 1 c', 'P2', ': 8 4 1 b'].join('\n'));
});

test('an old chart\'s P3 part is sung by both', () => {
  assert.deepEqual(brief(parseUltrastar('P1\n: 0 4 1 a\nP3\n: 8 4 2 b\nE')), ['a 1 1', 'b 2 both']);
});

test('a note without singer in a duet is kept for both', () => {
  const notes: ElementBody[] = [{ startBeat: 0, duration: 4, pitch: 1, syllable: 'a', singer: 1 }, { startBeat: 8, duration: 4, pitch: 2, syllable: 'new' }];
  assert.equal(notesToUltrastar(notes), ['P1', ': 0 4 1 a', ': 8 4 2 new', 'P2', ': 8 4 2 new'].join('\n'));
});

test('all five note types are read and written back', () => {
  const chart = ': 0 4 1 nor\n* 4 4 1 gold\nF 8 4 1 free\nR 12 4 1 rap\nG 16 4 1 goldrap';
  const notes = parseUltrastar(chart + '\nE');
  assert.deepEqual(notes.filter(isNote).map(n => [n.isGolden, n.isRap, n.isFreestyle]),
    [[false, false, false], [true, false, false], [false, false, true], [false, true, false], [true, true, false]]);
  assert.equal(notesToUltrastar(notes), chart);
});

test('solo charts are unchanged', () => {
  const solo = parseUltrastar(': 0 4 1 a\n- 6\n* 8 2 3  b\nE');
  assert.ok(solo.every(n => !('singer' in n)));
  assert.equal(notesToUltrastar(solo), ': 0 4 1 a\n- 6\n* 8 2 3  b');
});

test('singer names and headers', () => {
  assert.deepEqual(singerNames(chartHeaders(CHART)), { p1: 'Anna', p2: 'Ben' });
  assert.deepEqual(singerNames({ DUETSINGERP1: 'A', DUETSINGERP2: 'B' }), { p1: 'A', p2: 'B' });
  assert.deepEqual(singerNames({ VIDEO: 'v=x,p1=Whitney Houston,p2=Mariah Carey' }), { p1: 'Whitney Houston', p2: 'Mariah Carey' });
  assert.deepEqual(singerNames({ P1: 'Anna' }), { p1: 'Anna', p2: 'Singer 2' });
  assert.deepEqual(duetHeaderLines({ p1: 'Anna', p2: 'Ben' }), ['#P1:Anna', '#P2:Ben', '#DUETSINGERP1:Anna', '#DUETSINGERP2:Ben']);
});

test('a note text is cleaned, its word-ending space and letters stay', () => {
  assert.equal(cleanSyllable('gon\u00a0'), 'gon ');
  assert.equal(cleanSyllable('a\u200b\tb  c '), 'a b c ');
  assert.equal(cleanSyllable('three-'), 'three-');
  assert.equal(cleanSyllable('don’t~ '), 'don’t~ ');
});

const read = (chart: string) => parseUltrastar(chart).filter(isNote)
  .map(n => [n.startBeat, n.duration, n.pitch, n.syllable, n.isGolden, n.isRap, n.isFreestyle]);

test('a colon after the type letter changes nothing: F: is freestyle', () => {
  const plain = 'F 0 4 1 free\nR 4 4 1 rap\nG 8 4 1 goldrap';
  assert.deepEqual(read(plain.replace(/^(\w)/gm, '$1:')), read(plain));
  assert.equal(notesToUltrastar(parseUltrastar('F: 0 4 1 free\nR: 4 4 1 rap\nG:8 4 1 goldrap')), plain);
});

test('no space after the type', () => {
  assert.deepEqual(read(':0 4 1 a\n*4 4 -1 b\nF-8 4 1 c').map(n => n.slice(0, 4)), [[0, 4, 1, 'a'], [4, 4, -1, 'b'], [-8, 4, 1, 'c']]);
});

test('one space or tab separates the text, further ones belong to it', () => {
  assert.deepEqual(read(':\t0\t4\t1\tla \n: 4  4  1  la\n: 8 4 1 \tla').map(n => n[3]), ['la ', ' la', '\tla']);
});

test('a note without text is kept, also through writing', () => {
  const notes = parseUltrastar(': 0 4 1\n: 4 4 1 ');
  assert.deepEqual(notes.filter(isNote).map(n => n.syllable), ['', '']);
  assert.deepEqual(parseUltrastar(notesToUltrastar(notes)), notes);
});

test('a line that only looks like a note is not one', () => {
  assert.deepEqual(parseUltrastar('From 0 4 1 x\n: 0 4 x\n: 0 4 1x\n: a 4 1 x\nF\n:: 0 4 1 x'), []);
});

test('reading stops at E, not at other lines with an E', () => {
  assert.deepEqual(read(': 0 4 1 a\nEnd of verse\n: 4 4 1 b\n E \n: 8 4 1 c').map(n => n[3]), ['a', 'b']);
});

test("a comma in USDB's singer names", () => {
  const names = singerNames(chartHeaders('#VIDEO:v=x,p1=Ann%2C Jr,p2=Tom%2c Dick%2C Harry'));
  assert.deepEqual(names, { p1: 'Ann, Jr', p2: 'Tom, Dick, Harry' });
  assert.equal(singerNames({ P1: '100%2C' }).p1, '100%2C');   // only #VIDEO is written like that
});

test('dashes without a beat are no line break', () => {
  const breaks = parseUltrastar('- 6\n---\n-\n- x\n-8\n- 10 12\n- -4\n- 0').map(b => [b.type, b.startBeat]);
  assert.deepEqual(breaks, [['break', 6], ['break', 8], ['break', 10], ['break', -4], ['break', 0]]);
});
