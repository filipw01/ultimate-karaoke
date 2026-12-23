import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { describe, test } from 'node:test';
import { FakeSessions, evening, linesOf, summaryOf } from '../demo/fake-sessions.ts';
import { fill } from '../demo/texts.ts';
import { formatTime } from '../src/format.ts';
import { chartOf, drawScoreChart, songAt } from '../src/score-chart.ts';
import type { ChartLook, ChartModel } from '../src/score-chart.ts';
import { MAX_SESSION_NAME, MAX_SINGER_NAME, adopted, cleanName, eveningName, noteOf, percent, sessionName, slotsFor, songsText, whenText, withPerson } from '../src/sessions.ts';
import type { PersonLine, SessionView } from '../src/sessions-host.ts';
import en from '../languages/en.json' with { type: 'json' };
import type { Translate } from '../src/texts.ts';

const t: Translate = (key, ...args) => fill(en[key], args, 'en');
const read = (path: string) => readFileSync(new URL(path, import.meta.url), 'utf8');
/** As chrono writes the local moment, so that the test is right in every time zone. */
const utc = (...local: [number, number, number, number, number]) => new Date(...local).toISOString();

describe('as the core has it', () => {
  const camel = (name: string) => name.replace(/_(\w)/g, (_, letter: string) => letter.toUpperCase());
  const there = (file: string, name: string) => [...new RegExp(`pub struct ${name} \\{([\\s\\S]*?)\\n\\}`).exec(read(`../../../crates/uk-core/src/history/${file}.rs`))![1]!
    .matchAll(/^ {4}pub (\w+):/gm)].map(m => camel(m[1]!));
  const page = read('../src/sessions-host.ts');
  const here = (name: string) => [...new RegExp(`interface ${name} \\{([\\s\\S]*?)\\n\\}`).exec(page)![1]!.matchAll(/^ {2}readonly (\w+):/gm)].map(m => m[1]!);

  test('the same fields', () => {
    assert.deepEqual(here('ScorePoint'), there('score_lines', 'ScorePoint'));
    assert.deepEqual(here('SingerStats'), there('session_summary', 'SingerStats'));
    assert.deepEqual(here('PersonLine'), [...there('score_lines', 'PersonLine'), 'average', 'best', 'latest']);
    assert.deepEqual(here('SessionView'), [...there('singing_session', 'SingingSession'), 'songs']);
    assert.deepEqual(here('SungSong').filter(name => !there('performance', 'Performance').includes(name)), ['countsAsPlay']);
    assert.deepEqual(here('ChartSong').filter(name => !there('performance', 'Performance').includes(name)), []);
  });

  test('as long a name', () => {
    const longest = (path: string) => Number(/MAX_NAME_LENGTH: usize = (\d+)/.exec(read(`../../../crates/uk-core/src/${path}.rs`))![1]);
    assert.deepEqual([MAX_SESSION_NAME, MAX_SINGER_NAME], [longest('history/singing_session'), longest('players/player_config')]);
  });
});

describe('times in the formats of the language files', () => {
  const at = new Date(2026, 11, 9, 20, 5).getTime();
  test('moments', () => {
    assert.deepEqual(['d MMM yyyy, HH:mm', 'd MMM yyyy', 'd MMM', 'd MMM, HH:mm', 'HH:mm'].map(format => formatTime(at, format, 'en')),
      ['9 Dec 2026, 20:05', '9 Dec 2026', '9 Dec', '9 Dec, 20:05', '20:05']);
    assert.equal(formatTime(at, 'd MMM', 'de'), '9 Dez');
  });
  test('a day by its name, and in Polish the month as in a date', () => {
    assert.deepEqual([['dddd, d MMMM', 'en'], ['dddd, d MMMM yyyy', 'en'], ['dddd, d MMMM', 'pl']].map(([format, language]) => formatTime(at, format!, language!)),
      ['Wednesday, 9 December', 'Wednesday, 9 December 2026', 'Środa, 9 grudnia']);
  });
  test('a length in seconds', () => assert.deepEqual([80.9, 0, 3725, -1].map(value => formatTime(value, 'm\\:ss', 'en')), ['1:20', '0:00', '62:05', '0:00']));
  test('other formats are not its business', () => assert.deepEqual(['N0', '0.#', 'F1', ''].map(format => formatTime(1, format, 'en')), [null, null, null, null]));
});

describe('names', () => {
  test('an evening is its day, with the year where it is not this one', () => {
    const on = (year: number, name: string | null = null): SessionView => ({ id: 1, name, startedAtUtc: utc(year, 11, 19, 18, 50), endedAtUtc: null, songs: 1 });
    const now = new Date(2026, 11, 23).getTime();
    assert.deepEqual([on(2026), on(2025), on(2025, 'Birthday')].map(session => eveningName(t, session, now)), ['Saturday, 19 December', 'Friday, 19 December 2025', 'Birthday']);
    assert.deepEqual([1, 2].map(songs => songsText(t, songs)), ['1 song', '2 songs']);
  });

  test('as the core keeps them', () => {
    assert.deepEqual(['  Anna   Maria ', '   ', ''].map(name => cleanName(name, 24)), ['Anna Maria', null, null]);
    assert.equal(cleanName('🎤'.repeat(30), 24), '🎤'.repeat(24));
  });

  test('a space being typed stays; another name from elsewhere is shown', () => {
    assert.equal(adopted('Anna ', 'Anna'), 'Anna ');
    assert.equal(adopted('', null), '');
    assert.equal(adopted('Anna ', 'Bartek'), 'Bartek');
    assert.equal(adopted('Anna', null), '');
  });
});

describe('texts', () => {
  const session: SessionView = { id: 1, name: null, startedAtUtc: utc(2026, 11, 9, 20, 15), endedAtUtc: null, songs: 12 };
  test('a session without a name is called after its day', () => assert.deepEqual([sessionName(t, session), sessionName(t, { ...session, name: 'Party' })], ['9 Dec 2026', 'Party']));
  test('when it was', () => {
    assert.equal(whenText(t, session, 12), 'Since 9 Dec 2026, 20:15, still running · Songs sung: 12');
    assert.equal(whenText(t, { ...session, endedAtUtc: utc(2026, 11, 9, 23, 40) }, 12), '9 Dec 2026, 20:15 – 23:40 · Songs sung: 12');
  });
  test('a share as on the score screen', () => assert.deepEqual([0.874, 1, 0, null].map(percent), ['87 %', '100 %', '0 %', '—']));
  test('what was special about a song', () => {
    const song = { artist: 'A', title: 'B', startedAtUtc: session.startedAtUtc, sungSec: 80.4, finished: true, speed: 1, countsAsPlay: true, singers: [] };
    assert.deepEqual([song, { ...song, finished: false }, { ...song, speed: 0.8 }, { ...song, finished: false, speed: 1.1 }].map(one => noteOf(t, one)),
      ['', 'stopped at 1:20', 'Sung at 0.8×', 'stopped at 1:20  ·  Sung at 1.1×']);
  });
});

const people = (...names: string[]): PersonLine[] => names.map(name => (
  { personKey: name, displayName: name.toUpperCase(), points: [{ songIndex: 0, share: 0.5 }], average: 0.5, best: 0.5, latest: 0.5 }));
const ten = people('a', 'b', 'c', 'd', 'e', 'f', 'g', 'h', 'i', 'j');

describe('who has which colour', () => {
  test('the first eight, who have the most songs', () => assert.deepEqual([...slotsFor(ten)], [['a', 1], ['b', 2], ['c', 3], ['d', 4], ['e', 5], ['f', 6], ['g', 7], ['h', 8]]));

  test('another choice of songs: who stays keeps their colour, the others take the free ones', () => {
    assert.deepEqual([...slotsFor(people('x', 'c', 'y', 'a'), slotsFor(ten))], [['a', 1], ['c', 3], ['x', 2], ['y', 4]]);
  });

  test('switching one on or off repaints nobody', () => {
    const all = slotsFor(ten);
    const full = withPerson(all, 'i', true);
    assert.deepEqual([...full], [...all], 'no colour is left');
    const without = withPerson(all, 'c', false);
    assert.equal(without.has('c'), false);
    const then = withPerson(without, 'i', true);
    assert.equal(then.get('i'), 3);
    assert.deepEqual([...then].filter(([key]) => key !== 'i'), [...all].filter(([key]) => key !== 'c'));
  });
});

// ──── The chart ────

const LOOK: ChartLook = {
  font: 'Inter', ink: 'ink', muted: 'muted', surface: 'surface', raised: 'raised', grid: 'grid', axis: 'axis', lines: ['c1', 'c2', 'c3', 'c4', 'c5', 'c6', 'c7', 'c8'],
};
interface Drawn { readonly what: 'line' | 'dot' | 'box' | 'text'; readonly color: string; readonly at: readonly number[]; readonly text?: string }

/** Only what the chart uses. Every letter is half as wide as its font is high. */
class Paper {
  drawn: Drawn[] = [];
  fillStyle = '';
  strokeStyle = '';
  lineWidth = 1;
  font = '';
  textBaseline = '';
  lineCap = '';
  lineJoin = '';
  #path: number[] = [];
  #kind: Drawn['what'] = 'line';
  clearRect() { this.drawn = []; }
  beginPath() { this.#path = []; this.#kind = 'line'; }
  moveTo(...at: number[]) { this.#path.push(...at); }
  lineTo(...at: number[]) { this.#path.push(...at); }
  arc(x: number, y: number, radius: number) { this.#path = [x, y, radius]; this.#kind = 'dot'; }
  roundRect(...at: number[]) { this.#path = at.slice(0, 4); this.#kind = 'box'; }
  fill() { this.drawn.push({ what: this.#kind, color: this.fillStyle, at: this.#path }); }
  stroke() { this.drawn.push({ what: this.#kind, color: this.strokeStyle, at: this.#path }); }
  fillText(text: string, ...at: number[]) { this.drawn.push({ what: 'text', color: this.fillStyle, at, text }); }
  measureText(text: string) { return { width: [...text].length * 0.5 * Number(/(\d+)px/.exec(this.font)![1]) }; }
}

function draw(model: ChartModel, hover = -1, width = 716, height = 220) {
  const paper = new Paper();
  drawScoreChart(paper as unknown as CanvasRenderingContext2D, width, height, model, hover, LOOK);
  for (const { at, what, color } of paper.drawn) assert.ok(at.every(Number.isFinite), `${what} ${color} at ${at.join()}`);
  return {
    lines: paper.drawn.filter(one => one.what === 'line'), dots: paper.drawn.filter(one => one.what === 'dot'), box: paper.drawn.find(one => one.what === 'box')?.at,
    texts: paper.drawn.filter(one => one.what === 'text').map(one => one.text), find: (text: string) => paper.drawn.find(one => one.text === text)?.at,
  };
}
const modelOf = (songs: number, lines: readonly (readonly [string, readonly (readonly [number, number])[]])[], evenings: ChartModel['evenings'] = []): ChartModel => ({
  songs: Array.from({ length: songs }, (_, i) => ({ title: `Song ${i}`, when: `When ${i}` })),
  lines: lines.map(([name, points], i) => ({ slot: i + 1, name, points: points.map(([songIndex, share]) => ({ songIndex, share })) })), evenings,
});

describe('the chart', () => {
  test('what it shows: only who has a colour, and the evenings with their dates', () => {
    const scores = linesOf([...evening(utc(2026, 11, 9, 20, 0), 3, ['Anna', 'Bo'], 1), ...evening(utc(2026, 11, 12, 20, 0), 2, ['Anna'], 2)]);
    const chart = chartOf(t, scores, new Map([['anna', 5]]));
    assert.deepEqual(chart.lines.map(({ slot, name, points }) => [slot, name, points.length]), [[5, 'Anna', 5]]);
    assert.deepEqual(chart.evenings, [{ songIndex: 0, label: '9 Dec' }, { songIndex: 3, label: '12 Dec' }]);
    assert.equal(chart.songs[0]!.when, '9 Dec 2026, 20:00');
    assert.match(chart.songs[0]!.title, /.+ — .+/);
  });

  test('0 % is at the bottom, 100 % at the top; the songs go from edge to edge', () => {
    const { lines, texts } = draw(modelOf(3, [['Anna', [[0, 0], [1, 0.5], [2, 1]]]]));
    assert.deepEqual(lines.find(line => line.color === 'c1')!.at, [52, 196, 330, 103, 608, 10]);
    assert.deepEqual(texts, ['0 %', '50 %', '100 %', 'Anna']);
    assert.deepEqual(lines.filter(line => line.color === 'axis').map(line => line.at[1]), [196.5], 'the ground is stronger than the rest');
  });

  test('one song stands in the middle, as dots', () => {
    const { lines, dots } = draw(modelOf(1, [['Anna', [[0, 0.5]]]]));
    assert.equal(lines.some(line => line.color === 'c1'), false);
    assert.deepEqual(dots.map(dot => [dot.color, ...dot.at]), [['surface', 330, 103, 6], ['c1', 330, 103, 4]]);
  });

  test('where songs are close together there are no dots, but for the one under the pointer and who sang only once', () => {
    const many = modelOf(100, [['Anna', [[0, 0.5], [50, 0.6]]], ['Bo', [[70, 0.7]]]]);
    assert.deepEqual(draw(many).dots.map(dot => dot.color), ['surface', 'c2']);
    assert.deepEqual(draw(many, 50).dots.map(dot => [dot.color, dot.at[2]]), [['surface', 7], ['c1', 5], ['surface', 6], ['c2', 4]]);
  });

  test('a line between two evenings; a date that would touch the one before is left out', () => {
    const { lines, texts } = draw(modelOf(101, [['Anna', [[0, 0.5], [100, 0.6]]]], [
      { songIndex: 0, label: '9 Dec' }, { songIndex: 2, label: '10 Dec' }, { songIndex: 60, label: '12 Dec' },
    ]));
    assert.equal(lines.filter(line => line.color === 'grid' && line.at[0] === line.at[2]).length, 2);
    assert.deepEqual(texts.filter(text => text!.includes('Dec')), ['9 Dec', '12 Dec']);
  });

  test('up to four names at the ends, none over another; with more there is more room for the lines', () => {
    const ends = (...shares: number[]) => modelOf(2, shares.map((share, i) => [`Name ${i}`, [[0, 0.1], [1, share]]] as const));
    assert.deepEqual(draw(ends(0.2, 0.22, 0.8)).texts.filter(text => text!.startsWith('Name')), ['Name 0', 'Name 2']);
    const five = draw(ends(0.1, 0.3, 0.5, 0.7, 0.9));
    assert.deepEqual(five.texts.filter(text => text!.startsWith('Name')), []);
    assert.equal(five.lines.find(line => line.color === 'c1')!.at[2], 692);
  });

  test('the readout: the song, when, and everyone who sang it', () => {
    const model = modelOf(3, [['Anna', [[0, 0.5], [2, 0.874]]], ['Bo', [[0, 0.6], [1, 0.7]]]]);
    assert.deepEqual(draw(model, 2).texts.slice(-4), ['Song 2', 'When 2', '87 %', 'Anna']);
    assert.deepEqual(draw(model, 0).texts.slice(-6), ['Song 0', 'When 0', '50 %', 'Anna', '60 %', 'Bo']);
    assert.equal(draw(model).box, undefined);
  });

  test('it stays inside the chart, on the side with room', () => {
    const model: ChartModel = { ...modelOf(3, [['Anna', [[0, 0.5], [2, 0.8]]]]), songs: ['Short', 'x'.repeat(40), 'y'.repeat(300)].map(title => ({ title, when: 'now' })) };
    const [first, , last] = [0, 1, 2].map(song => draw(model, song));
    assert.ok(first!.box![0]! > 52);
    assert.ok(last!.box![0]! >= 0 && last!.box![0]! + last!.box![2]! <= 716);
    assert.ok(last!.texts.some(text => /^y+…$/.test(text!)), 'a title that is too long is cut');
  });

  test('the pointer takes the nearest song, also beside the chart', () => {
    const model = modelOf(3, []);
    assert.deepEqual([-50, 52, 190, 192, 608, 900].map(x => songAt(model, 716, 220, x)), [0, 0, 0, 1, 2, 2]);
    assert.deepEqual([songAt(modelOf(1, []), 716, 220, 5), songAt(modelOf(0, []), 716, 220, 5)], [0, -1]);
  });

  test('nothing was sung: nothing is drawn', () => assert.deepEqual(draw(modelOf(0, [])).texts, []));
  test('a chart without any room does not fail', () => void draw(modelOf(5, [['Anna', [[0, 0.5], [4, 0.6]]]]), 2, 10, 10));
});

describe('sessions that pretend', () => {
  test('an evening opens with its first song and ends after six hours without one', async () => {
    let now = new Date('2026-12-17T20:00:00Z');
    const fake = new FakeSessions(() => now);
    let told = 0;
    fake.onView(() => told++);
    assert.equal(fake.view.open, null);
    fake.sing(5);
    const tonight = fake.view.open!;
    assert.deepEqual([tonight.name, tonight.songs], [null, 5]);
    now = new Date('2026-12-18T01:30:00Z'); // past midnight, 5 h after the last song ended
    fake.sing();
    assert.deepEqual([fake.view.open!.id, fake.view.open!.songs], [tonight.id, 6]);
    now = new Date('2026-12-18T08:00:00Z');
    fake.sing();
    assert.notEqual(fake.view.open!.id, tonight.id);
    assert.equal(fake.view.past[0]!.id, tonight.id);
    assert.equal((await fake.summaryOf(tonight.id)).songs.length, 6);
    assert.equal(told, 3);
  });

  test('one that was stopped early is listed but never the best', () => {
    const [song] = evening('2026-12-17T20:00:00Z', 1, ['Anna'], 1);
    const summary = summaryOf([{ ...song!, sungSec: 10, singers: [['Anna', 1]] }, { ...song!, singers: [['Anna', 0.5]] }]);
    assert.deepEqual([summary.best!.share, summary.songs.map(one => one.countsAsPlay), summary.singers[0]!.songs, summary.singers[0]!.average], [0.5, [false, true], 2, 0.5]);
  });
});
