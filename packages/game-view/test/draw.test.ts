import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { describe, test } from 'node:test';
import { CODE_DARK, CODE_LIGHT, createPainter, drawScreen, isCodeAt, receive, warmUp } from '../src/index.ts';
import type { DisplayMessage, GameMessage, LaneInfo, NoteType, ScoreMessage, SettingsMessage } from '../src/index.ts';
import { blurPicture } from '../src/draw.ts';
import { fillIn, wrapText } from '../src/draw-stages.ts';
import { barTop, gameLayout } from '../src/layout.ts';
import { resultLayout } from '../src/draw-result.ts';
import { DEFAULT_THEME, mix, withAlpha } from '../src/theme.ts';
import { FakeContext, around, contextOf, fakeCanvas, frame, laneOf, line, note, right, screenAfter, songOf, stageOf, tickAt, track } from './helpers.ts';

const BLUE = DEFAULT_THEME.players.blue;
const RED = DEFAULT_THEME.players.red;
const settings = (rest: Partial<SettingsMessage> = {}): SettingsMessage =>
  ({ type: 'settings', noteBarStyle: 'Black', hideGridLines: true, reduceEffects: true, ...rest });

/** One phrase of 20 beats (2 s from 0 s), one player, no effects. */
const phrase = (...notes: ReturnType<typeof note>[]) => [track(line(...notes))];
const playing = (voices: ReturnType<typeof phrase>, ...more: GameMessage[]) => screenAfter(settings(), songOf(voices), stageOf('Playing'), ...more);
const layout = gameLayout(1920, 1080, 1);
const [lane] = layout.lanes;
const x = (beat: number, beats = 20) => lane!.x + (lane!.width * beat) / beats;
const near = (got: number[] | undefined, expected: number[]) => assert.deepEqual(got?.map(v => Math.round(v)), expected.map(v => Math.round(v)));

describe('where things are', () => {
  test('bars: large for one or two singers, smaller for more', () => {
    const [two, four] = [gameLayout(1920, 1080, 2), gameLayout(1920, 1080, 4)];
    assert.deepEqual([two.rows, two.barHeight, two.barRadius], [16, 40, 20]);
    assert.deepEqual([four.rows, four.barRadius], [12, four.barHeight / 2]);
    assert.ok(four.barHeight > four.rowHeight && four.barHeight <= 28);
  });
});

describe('bars', () => {
  const bars = (type: NoteType, sung = false, rest: Partial<SettingsMessage> = {}, nowSec = 5) => {
    const s = playing(phrase(note(0, 10, 0, 'a', type), note(10, 10, 0, 'b')), settings(rest), tickAt(0.1));
    if (sung) receive(s, tickAt(0.5, { beats: right(0, 10) }));
    receive(s, tickAt(1.9, { running: false }));
    return frame(s, nowSec);
  };
  test('video has a stronger backing for white targets', () => {
    const s = playing(phrase(note(0, 20)), tickAt(0.1));
    receive(s, stageOf('Playing', { hasVideo: true }));
    assert.equal(frame(s, 1).in('rgba(0, 0, 0, 0.55)').length, 1);
  });
  test('unsung pills have no outline or glow, regardless of legacy style', () => {
    for (const noteBarStyle of ['Black', 'White'] as const) {
      const ctx = bars('Normal', false, { noteBarStyle, reduceEffects: false });
      assert.equal(ctx.in('#ffffff3a').length, 2);
      assert.equal(ctx.images().length, 0);
      assert.equal(ctx.in(mix(BLUE, 0.55, '#ffffff', 140 / 255)).length, 0);
    }
  });
  test('the fill grows inside the bar up to what the microphone has told', () => {
    const s = screenAfter(settings(), songOf(phrase(note(0, 20)), [laneOf(1, 0, 200)]), stageOf('Playing'));
    receive(s, tickAt(0.1));
    // Display beat 10.5, 2 beats of delay: the singer is at beat 8.5.
    receive(s, tickAt(1.05, { beats: right(0, 9) }));
    const [fill] = frame(s, 1.05).in(withAlpha(BLUE, 0.85));
    near(fill!.args as number[], [x(0), fill!.args[1] as number, x(8.5) - x(0), layout.barHeight]);
    assert.deepEqual(fill!.clip, frame(s, 1.05).in('#ffffff3a')[0]!.rects[0]);
    // 20 ms later without a message: it glides on, to the end of the beat at most.
    near([(frame(s, 1.07).in(withAlpha(BLUE, 0.85))[0]!.args[2] as number)], [x(8.7) - x(0)]);
    near([(frame(s, 1.3).in(withAlpha(BLUE, 0.85))[0]!.args[2] as number)], [x(9) - x(0)]);
  });
  test('a wrong note is drawn on the row that was sung, over the bars', () => {
    const s = playing(phrase(note(0, 20, 0)), tickAt(0.1), tickAt(1, { beats: [0, 0, 0, 5, 0, 1, 0, 5], running: false }));
    const ctx = frame(s, 1);
    const [wrong] = ctx.in(withAlpha(BLUE, 0.5));
    const bar = ctx.in('#ffffff3a')[0]!.rects[0]!;
    near(wrong!.rects[0], [x(0), bar[1]! - 5 * layout.rowHeight, x(2) - x(0), layout.barHeight]);
    assert.equal(ctx.in(withAlpha(BLUE, 0.85)).length, 0);
  });
  test('golden: gold, microphone fill; half right: a golden border', () => {
    const ctx = bars('Golden', true);
    assert.ok(ctx.in(withAlpha(DEFAULT_THEME.golden, 0.2)).length && ctx.in(withAlpha(BLUE, 0.85)).length);
    assert.equal(ctx.in(withAlpha(DEFAULT_THEME.goldenSung, 0.9)).length, 1);
  });
  test('rap: dashes, then a whole border, with the microphone fill', () => {
    const before = bars('Rap');
    assert.deepEqual(before.in(withAlpha(DEFAULT_THEME.rap, 0.85)).map(p => p.dash), [[4, 4]]);
    assert.equal(before.text('R')[0]!.color, DEFAULT_THEME.rap);
    const after = bars('Rap', true);
    assert.equal(after.in(withAlpha(DEFAULT_THEME.rap, 0.85)).length, 0);
    assert.equal(after.in(withAlpha(DEFAULT_THEME.rap, 0.8)).length, 1);
    assert.ok(after.in(withAlpha(BLUE, 0.85)).length);
    assert.equal(after.text('R')[0]!.color, DEFAULT_THEME.text);
    assert.equal(bars('RapGolden').text('★').length, 1);
  });
  test('freestyle: dashes, then a border in the player\'s colour, with the microphone fill', () => {
    const before = bars('Freestyle');
    assert.deepEqual(before.in(withAlpha(DEFAULT_THEME.freestyle, 0.85)).map(p => p.dash), [[4, 4]]);
    const after = bars('Freestyle', true);
    assert.equal(after.in(withAlpha(DEFAULT_THEME.freestyle, 0.85)).length, 0);
    assert.equal(after.in(mix(BLUE, 0.9, '#ffffff', 1)).length, 1);
    assert.ok(after.in(withAlpha(BLUE, 0.85)).length);
    assert.equal(after.text('F')[0]!.color, DEFAULT_THEME.freestyle);
  });
  test('no dashes are left behind', () => assert.deepEqual(bars('Rap').in('#ffffff3a').map(p => p.dash), [[]]));
  test('every type shows its glow, and none with reduced effects', () => {
    for (const type of ['Normal', 'Golden', 'Rap', 'RapGolden', 'Freestyle'] as const) {
      assert.ok(bars(type, true, { reduceEffects: false }).images().length > 0, type);
      assert.equal(bars(type, true).images().length, 0, type);
    }
  });
  test('grid lines on every second row', () => {
    const lines = (hide: boolean) => bars('Normal', false, { hideGridLines: hide }).in('rgba(255, 255, 255, 0.133)').length;
    assert.deepEqual([lines(false), lines(true)], [8, 0]);
  });
  test('syllables only where they fit', () => {
    const s = playing(phrase(note(0, 2, 0, 'longlonglonglonglonglonglong'), note(2, 18, 0, 'fits')), tickAt(0));
    const inBars = frame(s).painted.filter(p => p.font.includes('16px') && p.call === 'fillText').map(p => p.args[0]);
    assert.deepEqual(inBars, ['fits', 'fits'], 'with its shadow');
  });
});

describe('a lane', () => {
  test('is empty until three seconds before its phrase', () => {
    const at = (sec: number) => frame(playing([track(line(note(100, 10)))], tickAt(sec, { running: false })), sec).in('#ffffff3a').length;
    assert.deepEqual([6.9, 7.1].map(at), [0, 1]);
  });
  test('rates a phrase in the app\'s language, also after the last one', () => {
    const s = playing(phrase(note(0, 20)), tickAt(2.3), { type: 'phrase', lane: 0, atSec: 2, rating: 8, full: true });
    const asked: string[] = [];
    const t = (key: string) => (asked.push(key), key);
    const [word] = frame(s, 2.34, { t }).images();
    assert.deepEqual(asked.filter(key => key.startsWith('rating.')), ['rating.perfect']);
    const [, left, top, width, height] = word!.args as number[];
    near([left! + width! / 2, top! + height! / 2], [960, lane!.y + lane!.height * 0.56]);
    receive(s, tickAt(3));
    assert.ok(Math.abs(frame(s, 3).images()[0]!.alpha - 0.35) < 0.001);
    receive(s, tickAt(2.3));
    receive(s, { type: 'phrase', lane: 0, atSec: 2, rating: 5, full: false });
    assert.equal(frame(s, 2.4).images().length, 0);
  });
  test('bursts with stars for a full phrase, and not with reduced effects', () => {
    const images = (reduceEffects: boolean) => {
      const s = playing(phrase(note(0, 20)), settings({ reduceEffects }), tickAt(1.9, { running: false }));
      const before = frame(s, 2).images().length;
      receive(s, { type: 'phrase', lane: 0, atSec: 1.7, rating: 0, full: true });
      return frame(s, 2).images().length - before;
    };
    assert.ok(images(false) > 20);
    assert.equal(images(true), 0);
  });
  test('the playhead is a choice', () => {
    const s = playing(phrase(note(0, 20)), tickAt(1, { running: false }));
    const lines = (showPlayhead: boolean) => frame(s, 1, { showPlayhead }).painted.filter(p => p.call === 'fillRect' && p.args[2] === 2);
    assert.equal(lines(false).length, 0);
    near(lines(true)[0]!.args as number[], [x(10) - 1, lane!.y, 2, lane!.height]);
  });
});

describe('the strip', () => {
  const two = [track(line(note(0, 10, 0, 'one '), note(10, 10, 0, 'two')), line(note(100, 4, 0, 'next'))), track(line(note(0, 10, 0, 'other')), line(note(200, 4, 0, 'far')))];
  const strip = (lanes: LaneInfo[], sec: number, ...more: GameMessage[]) =>
    frame(screenAfter(settings(), songOf(two, lanes), stageOf('Playing'), ...more, tickAt(sec, { running: false })), sec);
  test('the line in white, what was sung in the singer\'s colour, the next one below', () => {
    const ctx = strip([laneOf(2)], 1);
    const [white, colored] = ctx.text('one two');
    assert.deepEqual([white!.color, white!.clip, colored!.color], [DEFAULT_THEME.text, null, RED]);
    const letter = layout.lineSize * 0.5;
    near([colored!.clip![0]! + colored!.clip![2]!], [960 - (7 * letter) / 2 + 4 * letter]);
    assert.equal(ctx.text('next')[0]!.color, withAlpha('#ffffff', 0.72));
  });
  test('two voices at once: two lines in two colours, each with its next line', () => {
    const ctx = strip([laneOf(1), laneOf(2, 1)], 0.5);
    assert.deepEqual(ctx.text('one two').map(p => p.color), [DEFAULT_THEME.text, BLUE]);
    assert.deepEqual(ctx.text('other').filter(p => p.font.startsWith('700')).map(p => p.color), [DEFAULT_THEME.text, RED]);
    assert.deepEqual([ctx.text('next').length, ctx.text('far').length], [1, 1]);
    const top = (text: string) => ctx.text(text).find(p => p.font.startsWith('700'))!.args[2] as number;
    assert.ok(top('one two') < top('other'));
  });
  test('nobody sings here: the lyrics without lanes, in blue', () => {
    const ctx = strip([], 0.5);
    assert.equal(ctx.text('one two')[1]!.color, DEFAULT_THEME.leadIn);
    assert.ok(!ctx.texts().some(t => t.startsWith('Player')));
  });
  test('the lead-in bar shrinks for three seconds', () => {
    const bar = (sec: number) => strip([laneOf(2)], sec).in(DEFAULT_THEME.leadIn).filter(p => p.call === 'fill').map(p => p.rects[0]![2]);
    assert.deepEqual([6.9, 8.5].map(bar), [[], [288]]);
  });
  test('no timeline, no times', () => {
    const s = screenAfter(songOf(two, [laneOf(1)], { timeline: null }), stageOf('Playing'), tickAt(1));
    assert.ok(!frame(s, 1).texts().some(t => t.includes(':')));
  });
  test('with hidden words, up to all of them', () => {
    assert.equal(strip([laneOf(2)], 1, { type: 'lyrics', hiding: 'LastWord' }).text('one ███').length, 2);
    const all = strip([laneOf(2)], 1, { type: 'lyrics', hiding: 'All' });
    assert.equal(all.text('███ ███').length, 2, 'blocks, with the colour over them');
    assert.ok(!all.texts().some(t => t.includes('one')));
  });
  test('a line that is too long gets smaller', () => {
    const long = 'x'.repeat(200);
    const s = playing(phrase(note(0, 20, 0, long)), tickAt(0));
    const text = frame(s).text(long).find(p => p.font.startsWith('700'));
    const size = Number(/([\d.]+)px/.exec(text!.font)![1]);
    assert.ok(size < layout.lineSize);
    near([text!.args[1] as number, 200 * size * 0.5], [layout.voices[0]!.x, layout.voices[0]!.width]);
  });
  test('a line read from the right is swept from the right', () => {
    const s = playing(phrase(note(0, 10, 0, 'שלום '), note(10, 10, 0, 'לך')), tickAt(1, { running: false }));
    const [, colored] = frame(s, 1).text('שלום לך');
    const letter = layout.lineSize * 0.5;
    near([colored!.clip![0]!], [960 + 3.5 * letter - 5 * letter]);
  });
});

describe('the other screens', () => {
  const players = [{ playerId: 1, name: 'Ann', micName: 'Mic 1', color: 'blue', mark: 'plain' }, { playerId: 2, name: 'Bo', micName: 'Mic 2', color: 'red', mark: 'plain' }] as const;
  const display: DisplayMessage = { type: 'display', players, songbook: { qr: [[true, false], [false, true]], pin: '1234' } };
  const song = songOf(phrase(note(0, 20)));

  test('the start view', () => {
    const ctx = frame(screenAfter(display));
    assert.deepEqual(ctx.texts(), ['Karaoke', 'Ann', 'Bo', '<display.songbook>', '<display.pin>']);
    assert.equal(ctx.in(RED).length, 1);
    assert.deepEqual(ctx.painted[0]!.args, [0, 0, 1920, 1080]);
  });
  test('the countdown, and nothing at its end', () => {
    assert.deepEqual(frame(screenAfter(display, song, stageOf('Countdown', { countdown: 3 }))).texts(), ['3', 'Nine Lives · The Test Cats']);
    assert.deepEqual(frame(screenAfter(display, song, stageOf('Countdown'))).texts(), []);
  });
  test('paused: over the game, which stands still', () => {
    const s = screenAfter(display, song, stageOf('Paused'), tickAt(1, { running: false }));
    const ctx = frame(s, 50);
    assert.equal(ctx.texts().at(-1), '<display.paused>');
    assert.ok(ctx.texts().includes('PLAYER 1'));
    const own = frame(s, 50, { showPaused: false });
    assert.ok(!own.texts().includes('<display.paused>') && own.texts().includes('PLAYER 1'), 'the app\'s own pause screen');
  });
  test('the video is left free; without one the ground is drawn', () => {
    const picture = { image: {} as CanvasImageSource, width: 400, height: 400 };
    const draw = (hasVideo: boolean) =>
      frame(screenAfter(song, stageOf('Playing', { hasVideo }), tickAt(0)), 0, { pictures: { ...around.pictures, background: picture } });
    assert.equal(draw(true).painted[0]!.call, 'clearRect');
    assert.ok(!draw(true).images().some(p => (p.args[3] as number) > 1920), 'no ground');
    const [image] = draw(false).images();
    assert.ok(image!.args[0] !== picture.image && image!.alpha === 1);
  });
  test('before the speed falls back: a countdown over the game', () => {
    const dropping = frame(screenAfter(song, stageOf('Playing', { speedDrop: 2 }), tickAt(1)), 1);
    assert.deepEqual(dropping.texts().slice(-2), ['2', '<display.speed_drop>']);
    assert.ok(dropping.texts().includes('PLAYER 1'));
    assert.ok(Number(dropping.text('2').at(-1)!.args[2]) < layout.boxes[0]!.y / 1.5);
    assert.ok(!frame(screenAfter(song, stageOf('Playing'), tickAt(1)), 1).texts().includes('<display.speed_drop>'));
  });
  test('nothing but the video before the first tick', () => assert.deepEqual(frame(screenAfter(song, stageOf('Playing'))).texts(), []));

  const score: ScoreMessage = {
    type: 'score', atCoreSec: 10, speed: 0.75, stoppedAtSec: 65, skippedNotes: true, countsAsPlay: true,
    graph: { startSec: 5, endSec: 65, atSec: [5, 25, 45, 65], skipped: [] },
    rows: [{ ...players[0]!, score: 8000, possibleScore: 10_000, place: 1, difficulty: 'Easy', points: [0, 3000, 5000, 8000] }, { ...players[1]!, score: 1000, possibleScore: 10_000, place: 2, difficulty: 'Hard', points: [0, 500, 1000, 1000] }],
  };
  test('points count up even in blind mode, followed by crowns for every winner and no stars', () => {
    const s = screenAfter({ ...song, hidePoints: true }, score, stageOf('Score'));
    const at = (sec: number) => frame(s, sec);
    assert.equal(at(10).text('0 %').length, 2);
    for (const text of ['<display.stopped_at> · <display.sung_at_speed> · <display.skipped_not_counted>',
      'Ann', '<difficulty.Easy>', '80 %', '8 000', 'Bo', '<difficulty.Hard>', '10 %', '1 000'])
      assert.ok(at(13).texts().includes(text), text);
    const crowns = (sec: number) => at(sec).in(DEFAULT_THEME.golden).filter(p => p.call === 'fill').length;
    assert.deepEqual([crowns(11), crowns(13)], [0, 1]);
    assert.equal(at(14).images().length, 0);
    receive(s, { ...score, rows: score.rows.map(row => ({ ...row, place: 1 })) });
    assert.equal(crowns(13), 2);
    receive(s, { ...score, rows: score.rows.map(row => ({ ...row, place: 0 })) });
    assert.equal(crowns(13), 0);
  });
  test('duet details, tonight, and a refreshed next song without restarting the scores', () => {
    const msg: ScoreMessage = { ...score, countsAsPlay: false,
      tonight: [{ name: 'Ola', score: 41000, color: 'green', mark: 'ring' }],
      next: { title: 'Houdini', artist: 'Dua Lipa', singers: ['Ola', 'Jan'] },
      rows: [{ ...score.rows[0]!, voice: 0, voiceName: 'David Bowie', rating: 7, notesHitPercent: 86,
        goldenHit: 6, goldenTotal: 7, bestLine: 14, bestLineRating: 8 }] };
    const s = screenAfter(song, msg, stageOf('Score'));
    const read = () => frame(s, 15, { t: key => ({
      'result.next': 'Next: {0}', 'result.of': '{0} of {1}', 'result.line': 'line {0}',
    } as Record<string, string>)[key] ?? key }).texts();
    for (const text of ['display.not_counted', 'David Bowie', '86 %', '6 of 7', 'line 14 · result.line8', 'result.rank7',
      'RESULT.TONIGHT', 'Ola', '41 000', 'Next: Houdini · Dua Lipa', '· Ola, Jan'])
      assert.ok(read().some(s => s.includes(text)), text);
    receive(s, { ...msg, next: { title: 'Dancing Queen', artist: 'ABBA', singers: [] } });
    assert.ok(read().includes('Next: Dancing Queen · ABBA') && read().includes('8\u202f000'));
    assert.ok(!read().some(s => / s$/.test(s)), 'no countdown');
    receive(s, { ...msg, next: null });
    assert.ok(!read().some(s => s.includes('Next:')));
  });
  test('no golden notes omits the row, missing every golden note keeps it', () => {
    const draw = (goldenTotal: number) => frame(screenAfter(song, { ...score,
      rows: [{ ...score.rows[0]!, goldenTotal, goldenHit: 0 }] }, stageOf('Score')), 15);
    assert.equal(draw(0).text('<result.gold>').length, 0);
    assert.equal(draw(2).text('<result.gold>').length, 1);
    assert.equal(draw(0).text('<result.best>').length, 1);
  });
  test('an empty round explains the missing cards, a zero score still has a card', () => {
    const draw = (rows: ScoreMessage['rows']) => frame(screenAfter(song, { ...score, rows, countsAsPlay: false,
      next: { title: 'Again', artist: 'Cats', singers: [] } }, stageOf('Score')), 15);
    const empty = draw([]);
    assert.equal(empty.text('<result.nobody>').length, 1);
    assert.ok(!empty.texts().join().includes('display.not_counted'));
    assert.ok(empty.texts().join().includes('result.next'));
    const zero = draw([{ ...score.rows[0]!, score: 0, place: 0 }]);
    assert.equal(zero.text('<result.nobody>').length, 0);
    assert.equal(zero.text('Ann').length, 2, 'in the card and at the line');
  });
  test('sung to the end at normal speed: no note', () => {
    const s = screenAfter(song, { ...score, speed: 1, stoppedAtSec: null, skippedNotes: false }, stageOf('Score'));
    assert.deepEqual(frame(s, 20).texts().slice(0, 2), ['NINE LIVES · THE TEST CATS', 'Ann']);
  });
  const SINGERS = [['blue', 'plain'], ['red', 'plain'], ['blue', 'striped'], ['red', 'striped']] as const;
  const resultOf = (count: number, rest: Partial<ScoreMessage> = {}) => screenAfter({ ...song, hidePoints: true }, {
    ...score, ...rest, rows: SINGERS.slice(0, count).map(([color, mark], i) => ({
      ...score.rows[0]!, playerId: i + 1, name: `A rather long name ${i + 1}`, color, mark, place: 1, score: 8000 - i, points: [0, 3000, 5000, 8000 - i],
      rating: 6, voice: 1 as const, voiceName: 'David Bowie', notesHitPercent: 100, goldenHit: 12, goldenTotal: 12, bestLine: 34, bestLineRating: 8,
    })),
  }, stageOf('Score'));
  const textBoxes = (ctx: FakeContext) => ctx.painted.filter(p => p.call === 'fillText').map(p => {
    const size = Number(/(\d+(\.\d+)?)px/.exec(p.font)![1]);
    const [text, x, base, most] = p.args as [string, number, number, number?];
    const width = Math.min([...text].length * size / 2, most ?? Infinity);
    const left = p.align === 'right' ? x - width : p.align === 'center' ? x - width / 2 : x;
    return { text, size, base, align: p.align, left, right: left + width, top: base - size * 0.72, bottom: base + size * 0.2 };
  });
  const longLines = (ctx: FakeContext, color: string) => ctx.painted.filter(p => p.call === 'stroke' && p.color === color && p.points.length === 4);

  test('one graph: a line for each singer over the time of the song, also when the points were hidden', () => {
    for (const count of [1, 2, 3, 4]) {
      const ctx = frame(resultOf(count), 20);
      assert.equal(ctx.text('<result.graph>').length, 1);
      const lines = [...longLines(ctx, BLUE), ...longLines(ctx, RED)];
      assert.equal(lines.length, count);
      for (const { points } of lines) {
        const gaps = points.slice(1).map((p, i) => Math.round(p[0]! - points[i]![0]!));
        assert.equal(new Set(gaps).size, 1, 'the same time is as wide everywhere');
        for (const other of lines) if (other.points !== points)
          assert.ok(points.every((p, i) => !i || Math.abs(p[1]! - other.points[i]![1]!) > 10), 'equal singers\' lines are both seen');
        assert.ok(points.every((p, i) => !i || p[1]! < points[i - 1]![1]!), 'points go up');
      }
    }
  });
  test('microphones of one colour are told apart by the mark on the line', () => {
    const marks = frame(resultOf(4), 20).painted.filter(p => p.call === 'stroke' && p.points.length === 4 && p.dash.length);
    assert.equal(marks.length, 2, 'the two striped ones');
  });
  test('a skipped part is named, and dashed in every line', () => {
    const graph = { ...score.graph, skipped: [[25, 45]] as [number, number][] };
    const ctx = frame(resultOf(2, { graph }), 20);
    assert.equal(ctx.text('<result.skipped>').length, 1);
    for (const color of [BLUE, RED])
      assert.equal(ctx.painted.filter(p => p.call === 'stroke' && p.color === color && p.dash.length && p.points.length === 2 && p.alpha < 1).length, 1);
    assert.equal(frame(resultOf(2), 20).text('<result.skipped>').length, 0);
  });
  test('the names at the lines come when the points are counted: before, they would tell who won', () => {
    const names = (sec: number) => frame(resultOf(2), sec).texts().filter(t => t.startsWith('A rather')).length;
    assert.deepEqual([names(11), names(14)], [2, 4]);
  });
  test('one to four singers: nothing on the result covers anything else or leaves the screen', () => {
    const tonight = SINGERS.map(([color, mark], i) => ({ name: `Singer number ${i}`, score: 41_000, color, mark }));
    for (const count of [1, 2, 3, 4]) for (const rest of [{}, { tonight }]) {
      const all = { x: 82, y: 126, width: 1280, height: 804 };
      const { cards, graph } = resultLayout(count, all);
      assert.ok(graph.height > 380 && graph.y + graph.height <= 930);
      const boxes = [...cards, graph];
      assert.ok(boxes.every((a, i) => boxes.every((b, k) => i === k || a.x + a.width <= b.x || b.x + b.width <= a.x || a.y + a.height <= b.y || b.y + b.height <= a.y)));
      const ctx = frame(resultOf(count, { ...rest, next: { title: 'Houdini', artist: 'Dua Lipa', singers: ['Ola'] } }), 20);
      const texts = textBoxes(ctx);
      for (const [i, a] of texts.entries()) {
        assert.ok(a.left >= 0 && a.right <= 1920 && a.top >= 0 && a.bottom <= 1080, a.text);
        for (const b of texts.slice(i + 1))
          assert.ok(a.right <= b.left + 0.5 || b.right <= a.left + 0.5 || a.bottom <= b.top || b.bottom <= a.top, `${count}: "${a.text}" and "${b.text}"`);
      }
    }
  });
  /** Points have no upper limit: 100 a beat and 1000 a line, so about 120 000 for a whole song. */
  const TOPS = [0, 40, 900, 8000, 25_000, 26_000, 121_000, 268_000, 1_400_000];
  const langTexts = (lang: string): Record<string, string> => Object.assign({}, ...['../../../languages/', '../languages/'].map(folder =>
    JSON.parse(readFileSync(new URL(`${folder}${lang}.json`, import.meta.url), 'utf8'))));

  test('no label of the result lies on another: any points, one to four singers, small and large screens, both languages', () => {
    const tonight = SINGERS.map(([color, mark], i) => ({ name: `Singer number ${i}`, score: 41_000, color, mark }));
    for (const lang of ['en', 'pl']) {
      const texts = langTexts(lang);
      for (const [width, height] of [[1280, 720], [1920, 1080], [2560, 1080], [3840, 2160]] as const)
        for (const count of [1, 2, 3, 4]) for (const top of TOPS) for (const spreadOut of [0, 0.01, 0.9]) for (const rest of [{}, { tonight }]) {
          const s = resultOf(count, rest);
          const sung = s.score!;
          // Four is the most a duet can have: two for each voice, or all on one
          receive(s, { ...sung, rows: sung.rows.map((row, i) => {
            const points = Math.round(top * (1 - (spreadOut * i) / 4));
            return { ...row, voice: (i % 2) as 0 | 1, score: points, points: [0, points / 3, points / 2, points].map(Math.round) };
          }) });
          const where = `${lang} ${width}×${height}, ${count} singers, ${top} points, ${spreadOut}`;
          const ctx = frame(s, 20, { width, height, t: key => texts[key] ?? key });
          const boxes = textBoxes(ctx);
          for (const [i, a] of boxes.entries()) {
            assert.ok(a.left >= 0 && a.right <= 1920, `${where}: "${a.text}" leaves the screen`);
            for (const b of boxes.slice(i + 1))
              assert.ok(a.right <= b.left + 0.5 || b.right <= a.left + 0.5 || a.bottom <= b.top || b.bottom <= a.top, `${where}: "${a.text}" and "${b.text}"`);
          }
          const { graph } = resultLayout(count, { x: 82, y: 126, width: 1280, height: 804 });
          const axis = boxes.filter(b => b.align === 'right' && b.left > graph.x && b.right < graph.x + 200 && b.top > graph.y);
          assert.equal(axis[0]!.text, '0', where);
          assert.ok(axis.length >= 2 && Number(axis.at(-1)!.text.replace(/\D/g, '')) >= top, `${where}: the top is named`);
          for (const [i, b] of axis.slice(1).entries()) assert.ok(axis[i]!.base - b.base >= 1.6 * b.size, `${where}: "${b.text}" is too near`);
          const names = boxes.filter(b => b.text.startsWith('A rather') && b.top > graph.y).sort((a, b) => a.base - b.base);
          assert.equal(names.length, count, where);
          for (const [i, b] of names.slice(1).entries()) assert.ok(b.base - names[i]!.base >= 1.2 * b.size, `${where}: the names`);
        }
    }
  });
  test('what is on the songbook\'s code, for a click', () => {
    const s = screenAfter(display);
    assert.equal(isCodeAt(s, 1920, 1080, 1900 - 150, 1080 - 200), true);
    assert.equal(isCodeAt(s, 1920, 1080, 960, 540), false);
    assert.equal(isCodeAt(s, 600, 360, 600 - 75, 360 - 100), true, 'the box is smaller in a small window');
    assert.equal(isCodeAt(screenAfter(display, song, stageOf('Playing')), 1920, 1080, 1750, 880), false);
    assert.equal(isCodeAt(screenAfter({ ...display, songbook: null }), 1920, 1080, 1750, 880), false);
  });
  test('the sync test covers all and flashes with the click', () => {
    const s = screenAfter(display, { type: 'syncTest', running: true, firstClickCoreSec: 100, latencyMs: 200 });
    const flashes = (sec: number) => frame(s, sec).painted.some(p => p.call === 'fill' && p.color === DEFAULT_THEME.text && p.rects[0]?.[2] === 2 * 720 * 0.22);
    assert.deepEqual([100.1, 100.25, 100.4, 101.25].map(flashes), [false, true, false, true]);
  });
  test('the code\'s colours: dark on light, far enough apart, and neither pure', () => {
    const light = (hex: string) => [1, 3, 5].map(at => parseInt(hex.slice(at, at + 2), 16) / 255)
      .map(c => (c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4)).reduce((sum, c, i) => sum + c * [0.2126, 0.7152, 0.0722][i]!, 0);
    assert.ok((light(CODE_LIGHT) + 0.05) / (light(CODE_DARK) + 0.05) >= 7);
    assert.ok(![CODE_LIGHT, CODE_DARK].some(color => color === '#ffffff' || color === '#000000'));
  });
  test('the code: whole device pixels, and the light around it as it came', () => {
    const qr = Array.from({ length: 33 }, (_, r) => Array.from({ length: 33 }, (_, c) => (r + c) % 2 === 0));
    const s = screenAfter({ ...display, songbook: { qr, pin: null } });
    const modules = frame(s, 0, { scale: 1.5 }).in(CODE_DARK).find(p => p.rects.length > 100)!.rects;
    assert.equal(modules.length, 545);
    for (const value of modules.flat()) assert.ok(Math.abs(value * 2.25 - Math.round(value * 2.25)) < 1e-6);
    assert.equal(modules[0]![2]! * 2.25, 16);
  });
});

describe('helpers', () => {
  test('long titles break at spaces, others between letters', () => {
    const wrap = (text: string) => wrapText(text, 5, part => [...part].length);
    assert.deepEqual(wrap('ab cd ef'), ['ab cd', 'ef']);
    assert.deepEqual(wrap('さくらさくらさ'), ['さくらさく', 'らさ']);
    assert.deepEqual(wrap('a bcdefgh i'), ['a', 'bcdef', 'gh i']);
    assert.deepEqual(wrap(''), []);
  });
  test('values in texts, also with formats', () => {
    assert.equal(fillIn('Stopped at {0:m\\:ss} — until then', '1:05'), 'Stopped at 1:05 — until then');
    assert.equal(fillIn('PIN {0}', '$&'), 'PIN $&');
  });
  test('colours', () => {
    assert.equal(withAlpha('#4F8EF7', 0.5), 'rgba(79, 142, 247, 0.5)');
    assert.equal(mix('#000000', 0.5, '#ffffff', 0.5), 'rgba(128, 128, 128, 0.75)');
    assert.throws(() => withAlpha('red', 1), /red/);
  });
  test('the blurred picture keeps its shape', () => {
    const { painter } = frame(screenAfter());
    const blurred = blurPicture(painter, { image: {} as CanvasImageSource, width: 300, height: 200 });
    assert.deepEqual([blurred.width, blurred.height], [960, 640]);
  });
});

test('warming up draws every line and makes the pictures a frame then reuses', () => {
  let made = 0;
  const ctx = new FakeContext();
  const canvases: FakeContext[] = [];
  const painter = createPainter(ctx as unknown as CanvasRenderingContext2D, undefined, () => {
    const canvas = fakeCanvas();
    made++;
    canvases.push(contextOf(canvas));
    return canvas;
  });
  const s = screenAfter(songOf([track(line(note(0, 4, 0, 'あ')), line(note(4, 4, 0, 'क')))]), stageOf('Playing'), tickAt(0, { beats: right(0, 2) }));
  warmUp(painter, s, around);
  assert.ok(canvases.some(c => c.text('あ').length === 3 && c.text('क').length === 3), 'in the three sizes it is sung in');
  assert.deepEqual(ctx.painted, [], 'nothing of it is on the screen');
  const before = made;
  assert.ok(before > 10);
  for (let sec = 0; sec < 1; sec += 0.05) drawScreen(painter, s, around, sec);
  assert.equal(made, before);
  drawScreen(painter, s, { ...around, scale: 2 }, 0);
  assert.ok(made > before, 'another screen needs other glows');
});

test('warming up reads no canvas that has a song\'s picture, and what fails in it stays in it', t => {
  const warned = t.mock.method(console, 'warn', () => {});
  const picture = { image: {} as CanvasImageSource, width: 300, height: 300 };
  const withCover = { ...around, pictures: { ...around.pictures, cover: picture, background: picture } };
  const ctx = new FakeContext();
  const painter = createPainter(ctx as unknown as CanvasRenderingContext2D, undefined, fakeCanvas);
  const s = screenAfter(songOf([track(line(note(0, 4)))]), stageOf('Playing', { hasVideo: false }), tickAt(0));
  drawScreen(painter, s, withCover, 0);
  assert.throws(() => ctx.getImageData(), { name: 'SecurityError' }, 'the cover\'s ground is on the screen');
  const before = ctx.painted.length;
  warmUp(painter, s, withCover);
  assert.equal(warned.mock.callCount(), 0);
  assert.equal(ctx.painted.length, before);

  const failing = createPainter(ctx as unknown as CanvasRenderingContext2D, undefined, () => { throw new Error('no canvas left'); });
  warmUp(failing, s, withCover);
  assert.equal(warned.mock.callCount(), 1);
  assert.equal(ctx.painted.length, before);
});

test('the previous rating can outlast the phrase, but its fill stays on the old notes', () => {
  // The floor check at 9.233 s. Its third phrase starts at beat 72 (9.2 s).
  const voice = track(
    line(note(36, 6, 7), note(44, 6, 5), note(52, 6, 4), note(60, 6, 2)),
    line(note(72, 8), note(84, 8, 4), note(96, 8, 7), note(108, 8, 12)),
  );
  const lanes = [1, 2, 3, 4].map(id => laneOf(id));
  const s = screenAfter(settings(), songOf([voice], lanes, { gapMs: 2000 }), stageOf('Playing'),
    tickAt(8.6, { beats: right(60, 66), scores: [6800] }));
  assert.ok(frame(s, 8.6).in(withAlpha(BLUE, 0.85)).length);
  receive(s, { type: 'phrase', lane: 0, atSec: 8.7, rating: 8, full: true });
  receive(s, tickAt(9.233));
  const asked: string[] = [];
  const before = frame(s, 9.233, { t: key => (asked.push(key), key) });
  assert.ok(asked.includes('rating.perfect'));
  assert.ok(before.text('6\u202f800').length);
  assert.equal(before.in('#ffffff3a').length, 16);
  assert.equal(before.in(withAlpha(BLUE, 0.85)).length, 0);
  receive(s, tickAt(9.5, { beats: right(72, 75) }));
  assert.equal(frame(s, 9.5).in(withAlpha(BLUE, 0.85)).length, 1);
});

test('duet headers use chart descriptions or a localized fallback, leaving solos and merged voices alone', () => {
  const voice = track(line(note(0, 20)));
  const draw = (count: number, lanes: LaneInfo[]) => frame(screenAfter(settings(), songOf(Array(count).fill(voice), lanes),
    stageOf('Playing'), tickAt(1)), 1, { t: key => key === 'book.voice' ? 'Głos {0}' : key });
  const first = laneOf(1, 0, 0, { voiceName: 'Freddie Mercury' });
  const ctx = draw(2, [first, laneOf(2, 1, 0, { voiceName: ' ' })]);
  assert.ok(ctx.texts().includes('Freddie Mercury'));
  assert.ok(ctx.texts().includes('Głos 2'));
  assert.ok(!draw(1, [first]).texts().includes('Freddie Mercury'));
  assert.ok(!draw(3, [laneOf(1, 2)]).texts().includes('Głos 3'));
  const long = draw(2, [laneOf(1, 0, 0, { name: 'A'.repeat(500), voiceName: 'B'.repeat(500) })]);
  assert.equal(long.texts().filter(s => /^[AB]+…$/.test(s)).length, 2);
});

test('with two lanes a bar on the top or bottom row stays inside its lane, under the name and the points', () => {
  const two = gameLayout(1280, 720, 2);
  assert.ok(two.barHeight > two.rowHeight, 'the case: bars taller than a row');
  for (const area of two.lanes) {
    for (const row of [0, two.rows - 1]) {
      const top = barTop(area, two, row);
      assert.ok(top >= area.y && top + two.barHeight <= area.y + area.height + 1e-9, `row ${row}`);
    }
  }
});
