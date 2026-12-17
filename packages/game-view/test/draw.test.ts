import assert from 'node:assert/strict';
import { describe, test } from 'node:test';
import { codeClickAt, createPainter, drawScreen, receive, warmUp } from '../src/index.ts';
import type { GameMessage, LaneInfo, NoteType, ScoreMessage, SettingsMessage } from '../src/index.ts';
import { blurPicture } from '../src/draw.ts';
import { fillIn, wrapText } from '../src/draw-stages.ts';
import { gameLayout } from '../src/layout.ts';
import { DEFAULT_THEME, mix, withAlpha } from '../src/theme.ts';
import { FakeContext, around, fakeCanvas, frame, laneOf, line, note, right, screenAfter, songOf, stageOf, tickAt, track } from './helpers.ts';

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
  test('lanes over the strip, the progress bar at the bottom edge', () => {
    const { lanes, lyrics, progress, rows, barHeight, barRadius, lineSize } = gameLayout(1920, 1080, 2);
    assert.deepEqual([progress.y, progress.height, lineSize, rows, barHeight, barRadius], [1074, 6, 46, 16, 40, 8]);
    near([lyrics.y, lyrics.y + lyrics.height], [949, 1074]);
    near(Object.values(lanes[0]!), [24, 12, 1872, 450.5]);
    near(Object.values(lanes[1]!), [24, 486.5, 1872, 450.5]);
    assert.deepEqual(gameLayout(1920, 1080, 4).lanes.length, 4);
    assert.deepEqual([gameLayout(1920, 1080, 4).barHeight, gameLayout(1920, 1080, 4).barRadius], [28, 4]);
  });
  test('a small window gets small letters and no negative sizes', () => {
    const small = gameLayout(300, 100, 4);
    assert.equal(small.lineSize, 22);
    assert.ok(small.lanes.every(l => l.width >= 0 && l.height >= 0));
  });
});

describe('bars', () => {
  const bars = (type: NoteType, sung = false, rest: Partial<SettingsMessage> = {}, nowSec = 5) => {
    const s = playing(phrase(note(0, 10, 0, 'a', type), note(10, 10, 0, 'b')), settings(rest), tickAt(0.1));
    if (sung) receive(s, tickAt(0.5, { beats: right(0, 10) }));
    receive(s, tickAt(1.9, { running: false }));
    return frame(s, nowSec);
  };
  test('black and white, with a border in the player\'s colour', () => {
    const black = bars('Normal');
    near(black.in('rgba(0, 0, 0, 0.45)')[0]!.rects[0], [x(0), black.in('rgba(0, 0, 0, 0.45)')[0]!.rects[0]![1]!, lane!.width / 2, layout.barHeight]);
    assert.equal(black.in(mix(BLUE, 0.55, '#ffffff', 140 / 255)).length, 2);
    const white = bars('Normal', false, { noteBarStyle: 'White' });
    assert.equal(white.in('rgba(255, 255, 255, 0.18)').length, 2);
    assert.equal(white.in(mix(BLUE, 0.55, '#ffffff', 89 / 255)).length, 2);
  });
  test('the fill grows inside the bar up to what the microphone has told', () => {
    const s = screenAfter(settings(), songOf(phrase(note(0, 20)), [laneOf(1, 0, 200)]), stageOf('Playing'));
    receive(s, tickAt(0.1));
    // Display beat 10.5, 2 beats of delay: the singer is at beat 8.5.
    receive(s, tickAt(1.05, { beats: right(0, 9) }));
    const [fill] = frame(s, 1.05).in(withAlpha(BLUE, 0.85));
    near(fill!.args as number[], [x(0), fill!.args[1] as number, x(8.5) - x(0), layout.barHeight]);
    assert.deepEqual(fill!.clip, frame(s, 1.05).in('rgba(0, 0, 0, 0.45)')[0]!.rects[0]);
    // 20 ms later without a message: it glides on, to the end of the beat at most.
    near([(frame(s, 1.07).in(withAlpha(BLUE, 0.85))[0]!.args[2] as number)], [x(8.7) - x(0)]);
    near([(frame(s, 1.3).in(withAlpha(BLUE, 0.85))[0]!.args[2] as number)], [x(9) - x(0)]);
  });
  test('a wrong note is drawn on the row that was sung, over the bars', () => {
    const s = playing(phrase(note(0, 20, 0)), tickAt(0.1), tickAt(1, { beats: [0, 0, 0, 5, 0, 1, 0, 5], running: false }));
    const ctx = frame(s, 1);
    const [wrong] = ctx.in(withAlpha(BLUE, 0.5));
    const bar = ctx.in('rgba(0, 0, 0, 0.45)')[0]!.rects[0]!;
    near(wrong!.rects[0], [x(0), bar[1]! - 5 * layout.rowHeight, x(2) - x(0), layout.barHeight]);
    assert.equal(ctx.in(withAlpha(BLUE, 0.85)).length, 0);
  });
  test('golden: gold, also its fill; half right: a golden border', () => {
    const ctx = bars('Golden', true);
    assert.ok(ctx.in(withAlpha(DEFAULT_THEME.golden, 0.2)).length && ctx.in(withAlpha(DEFAULT_THEME.goldenSung, 0.85)).length);
    assert.equal(ctx.in(withAlpha(DEFAULT_THEME.goldenSung, 0.9)).length, 1);
  });
  test('rap: dashes, then a whole border, never filled', () => {
    const before = bars('Rap');
    assert.deepEqual(before.in(withAlpha(DEFAULT_THEME.rap, 0.85)).map(p => p.dash), [[4, 4]]);
    assert.equal(before.text('R')[0]!.color, DEFAULT_THEME.rap);
    const after = bars('Rap', true);
    assert.equal(after.in(withAlpha(DEFAULT_THEME.rap, 0.85)).length, 0);
    assert.equal(after.in(withAlpha(DEFAULT_THEME.rap, 0.8)).length, 1);
    assert.equal(after.in(withAlpha(BLUE, 0.85)).length, 0);
    assert.equal(after.text('R')[0]!.color, DEFAULT_THEME.text);
    assert.equal(bars('RapGolden').text('★').length, 1);
  });
  test('freestyle: dashes, then a border in the player\'s colour, never filled', () => {
    const before = bars('Freestyle');
    assert.deepEqual(before.in(withAlpha(DEFAULT_THEME.freestyle, 0.85)).map(p => p.dash), [[4, 4]]);
    const after = bars('Freestyle', true);
    assert.equal(after.in(withAlpha(DEFAULT_THEME.freestyle, 0.85)).length, 0);
    assert.equal(after.in(mix(BLUE, 0.9, '#ffffff', 1)).length, 1);
    assert.equal(after.in(withAlpha(BLUE, 0.85)).length, 0);
    assert.equal(after.text('F')[0]!.color, DEFAULT_THEME.freestyle);
  });
  test('no dashes are left behind', () => assert.deepEqual(bars('Rap').in(mix(BLUE, 0.55, '#ffffff', 140 / 255)).map(p => p.dash), [[]]));
  test('every type shows its glow, and none with reduced effects', () => {
    for (const type of ['Normal', 'Golden', 'Rap', 'RapGolden', 'Freestyle'] as const) {
      assert.ok(bars(type, true, { reduceEffects: false }).images().length > 3, type);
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
  test('shows name, score and five meter bars', () => {
    const ctx = frame(playing(phrase(note(0, 20)), tickAt(0, { scores: [1234], levels: [1] })));
    assert.equal(ctx.text('Player 1   1234')[0]!.color, BLUE);
    assert.ok(ctx.in(BLUE).some(p => p.call === 'fill' && p.rects.length === 5));
  });
  test('is empty until three seconds before its phrase', () => {
    const at = (sec: number) => frame(playing([track(line(note(100, 10)))], tickAt(sec, { running: false })), sec).texts().some(t => t.startsWith('Player'));
    assert.deepEqual([6.9, 7.1].map(at), [false, true]);
  });
  test('rates a phrase in the app\'s language, also after the last one', () => {
    const s = playing(phrase(note(0, 20)), tickAt(2.3), { type: 'phrase', lane: 0, atSec: 2, rating: 8, full: true });
    const asked: string[] = [];
    const t = (key: string) => (asked.push(key), key);
    const [word] = frame(s, 2.34, { t }).images();
    assert.deepEqual(asked, ['rating.perfect']);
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
    const width = 7 * 46 * 0.5;
    near([colored!.clip![0]! + colored!.clip![2]!], [960 - width / 2 + 4 * 46 * 0.5]);
    assert.equal(ctx.text('next')[0]!.color, withAlpha('#ffffff', 0.6));
    near(ctx.in(RED).filter(p => p.call === 'fillRect')[0]!.args as number[], [0, 1074, 19.2, 6]);
  });
  test('two voices at once: two lines in two colours, no next line', () => {
    const ctx = strip([laneOf(1), laneOf(2, 1)], 0.5);
    assert.deepEqual(ctx.text('one two').map(p => p.color), [DEFAULT_THEME.text, BLUE]);
    assert.deepEqual(ctx.text('other').filter(p => p.font.startsWith('700')).map(p => p.color), [DEFAULT_THEME.text, RED]);
    assert.equal(ctx.text('next').length, 0);
    const top = (text: string) => ctx.text(text).find(p => p.font.startsWith('700'))!.args[2] as number;
    assert.ok(top('one two') < top('other'));
  });
  test('nobody sings here: the lyrics without lanes, in blue', () => {
    const ctx = strip([], 0.5);
    assert.equal(ctx.text('one two')[1]!.color, DEFAULT_THEME.leadIn);
    assert.ok(!ctx.texts().some(t => t.startsWith('Player')));
  });
  test('the lead-in bar shrinks for three seconds', () => {
    const bar = (sec: number) => strip([laneOf(2)], sec).in(DEFAULT_THEME.leadIn).filter(p => p.call === 'fillRect').map(p => p.args[2]);
    assert.deepEqual([6.9, 8.5].map(bar), [[], [288]]);
  });
  test('times, and the speed when it is not 1', () => {
    assert.deepEqual(strip([laneOf(1)], 65).texts().filter(t => t.includes(':')), ['1:05', '0:35']);
    const slow = screenAfter(settings(), songOf(two), stageOf('Playing'), tickAt(1, { speed: 0.75 }));
    assert.equal(frame(slow, 1).text('0.75×').length, 1);
    assert.ok(!strip([laneOf(1)], 1).texts().some(t => t.includes('×')));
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
    assert.ok(size < 46);
    near([text!.args[1] as number, 200 * size * 0.5], [24, 1872]);
  });
  test('a line read from the right is swept from the right', () => {
    const s = playing(phrase(note(0, 10, 0, 'שלום '), note(10, 10, 0, 'לך')), tickAt(1, { running: false }));
    const [, colored] = frame(s, 1).text('שלום לך');
    near([colored!.clip![0]!], [960 + 3.5 * 23 - 5 * 23]);
  });
});

describe('the other screens', () => {
  const players = [{ playerId: 1, name: 'Ann', color: 'blue' as const }, { playerId: 2, name: 'Bo', color: 'red' as const }];
  const display: GameMessage = { type: 'display', number: 2, players, windowHint: true, codeFullScreen: false,
    songbook: { qr: [[true, false], [false, true]], url: 'http://192.168.1.5:8080', pin: '1234' } };
  const song = songOf(phrase(note(0, 20)));

  test('the start view', () => {
    const ctx = frame(screenAfter(display));
    assert.deepEqual(ctx.texts(), ['Karaoke', '<display.label>', 'Ann', 'Bo', '<display.double_click_f_fullscreen>', '<display.songbook>', '<display.pin>']);
    assert.equal(ctx.in(RED).length, 1);
    assert.deepEqual(ctx.painted[0]!.args, [0, 0, 1920, 1080]);
  });
  test('"get ready"', () => {
    const ctx = frame(screenAfter(display, song, stageOf('Preview')));
    assert.deepEqual(ctx.texts().slice(0, 3), ['<display.get_ready>', 'Nine Lives', 'The Test Cats']);
    assert.ok(ctx.texts().includes('<display.songbook>'));
  });
  test('the countdown, and nothing at its end', () => {
    assert.deepEqual(frame(screenAfter(display, song, stageOf('Countdown', { countdown: 3 }))).texts(), ['3']);
    assert.deepEqual(frame(screenAfter(display, song, stageOf('Countdown'))).texts(), []);
  });
  test('paused: over the game, which stands still', () => {
    const s = screenAfter(display, song, stageOf('Paused'), tickAt(1, { running: false }));
    const ctx = frame(s, 50);
    assert.equal(ctx.texts().at(-1), '<display.paused>');
    assert.ok(ctx.texts().includes('0:01'));
  });
  test('the video is left free; without one the background is drawn', () => {
    const picture = { image: {} as CanvasImageSource, width: 400, height: 400 };
    const draw = (hasVideo: boolean) =>
      frame(screenAfter(song, stageOf('Playing', { hasVideo }), tickAt(0)), 0, { pictures: { ...around.pictures, background: picture } });
    assert.equal(draw(true).painted[0]!.call, 'clearRect');
    assert.ok(!draw(true).images().some(p => p.args[0] === picture.image));
    const [image] = draw(false).images();
    assert.deepEqual([image!.args, image!.alpha], [[picture.image, 0, -420, 1920, 1920], 0.55]);
  });
  test('before the speed falls back: a countdown over the game', () => {
    const dropping = frame(screenAfter(song, stageOf('Playing', { speedDrop: 2 }), tickAt(1)), 1);
    assert.deepEqual(dropping.texts().slice(-2), ['2', '<display.speed_drop>']);
    assert.ok(dropping.texts().includes('0:01'));
    assert.ok(!frame(screenAfter(song, stageOf('Playing'), tickAt(1)), 1).texts().includes('<display.speed_drop>'));
  });
  test('nothing but the video before the first tick', () => assert.deepEqual(frame(screenAfter(song, stageOf('Playing'))).texts(), []));

  const score: ScoreMessage = {
    type: 'score', atCoreSec: 10, speed: 0.75, stoppedAtSec: 65, skippedNotes: true, countsAsPlay: true,
    rows: [{ ...players[0]!, score: 8000, possibleScore: 10_000, place: 1, difficulty: 'Easy', trend: null }, { ...players[1]!, score: 1000, possibleScore: 10_000, place: 2, difficulty: 'Hard', trend: null }],
  };
  test('the scores count up, then the trophies and the stars', () => {
    const s = screenAfter(song, score, stageOf('Score'));
    const at = (sec: number) => frame(s, sec);
    assert.ok(at(10).texts().filter(t => t === '0 %').length === 2);
    assert.deepEqual(at(12).texts().slice(1), [
      '<display.stopped_at>  ·  <display.sung_at_speed>  ·  <display.skipped_not_counted>',
      'Ann', '<difficulty.Easy>', '80 %', '8000', 'Bo', '<difficulty.Hard>', '10 %', '1000',
    ]);
    const trophies = (sec: number) => [0, 1].map(i => at(sec).in(DEFAULT_THEME.trophies[i]!).some(p => p.call === 'fill'));
    assert.deepEqual([11, 12.2, 13].map(trophies), [[false, false], [false, true], [true, true]]);
    assert.equal(at(12).images().length, 0);
    assert.ok(at(14).images().length > 10);
    receive(s, settings());
    assert.equal(at(14).images().length, 0);
  });
  test('sung to the end at normal speed: no note', () => {
    const s = screenAfter(song, { ...score, speed: 1, stoppedAtSec: null, skippedNotes: false }, stageOf('Score'));
    assert.deepEqual(frame(s, 20).texts().slice(0, 2), ['Nine Lives', 'Ann']);
  });
  test('each singer\'s last songs under their bar, this one ringed', () => {
    const [ann, bo] = score.rows;
    const s = screenAfter(song, {
      ...score, rows: [{ ...ann!, trend: { shares: [0.5, 0.7, 0.6, 0.8], endsWithThisSong: true } }, { ...bo!, trend: { shares: [0.1], endsWithThisSong: true } }],
    }, stageOf('Score'));
    assert.ok(!frame(s, 12.4).texts().includes('<display.trend_title>'), 'it would tell who won');
    const ctx = frame(s, 14);
    assert.deepEqual(ctx.texts().slice(6, 11), ['<display.trend_title>', '50 %', '70 %', '60 %', '80 %']);
    assert.equal(ctx.texts().filter(t => t.startsWith('<display.trend_first')).length, 1);
    const tops = ['50 %', '70 %', '60 %'].map(t => ctx.text(t)[0]!.args[2] as number);
    assert.ok(tops[1]! < tops[2]! && tops[2]! < tops[0]!);
    assert.equal(ctx.painted.filter(p => p.call === 'fill' && p.rects[0]?.[2] === 30).length, 1);
    assert.equal(ctx.painted.filter(p => p.call === 'stroke' && p.width === 5).length, 1);
  });
  test('four graphs get smaller together instead of leaving the screen', () => {
    const trend = { shares: Array.from({ length: 10 }, (_, i) => i / 10), endsWithThisSong: true };
    const rows = [1, 2, 3, 4].map(playerId => ({ ...score.rows[0]!, playerId, place: 0, trend }));
    const scales: number[] = [];
    const ctx = new FakeContext();
    ctx.setTransform = ((scale: number) => void scales.push(scale)) as never;
    const painter = createPainter(ctx as unknown as CanvasRenderingContext2D, undefined, fakeCanvas);
    drawScreen(painter, screenAfter(song, { ...score, rows }, stageOf('Score')), { ...around, width: 1280, height: 720 }, 30);
    const smallest = Math.min(...scales);
    assert.ok(smallest < 0.8 && smallest > 0.5, `${smallest}`);
    const lowest = Math.max(...ctx.painted.filter(p => p.call === 'fillText').map(p => p.args[2] as number));
    assert.ok(lowest * smallest < 720 - 40 && lowest * smallest > 500);
    assert.equal(scales.at(-1), 1);
  });
  test('the code fills the screen: black on white, with address and PIN, over everything', () => {
    const s = screenAfter({ ...display, codeFullScreen: true } as GameMessage, song, score, stageOf('Score'));
    const ctx = frame(s, 12, { width: 1280, height: 800 });
    assert.deepEqual(ctx.texts(), ['http://192.168.1.5:8080', '<display.pin>', '<display.qr_close>']);
    assert.deepEqual([ctx.painted[0]!.color, ctx.painted[0]!.args], ['#ffffff', [0, 0, 1280, 800]]);
    const [first] = ctx.in('#000000').find(p => p.rects.length === 2)!.rects;
    assert.ok(first![2]! * 2 > 550, 'as large as it fits');
    assert.ok(first![1]! + 2 * first![3]! < (ctx.text('http://192.168.1.5:8080')[0]!.args[2] as number));
    const off = screenAfter({ ...display, songbook: null, codeFullScreen: true } as GameMessage);
    assert.ok(frame(off).texts().includes('Karaoke'));
  });
  test('a click on the code opens it, a click anywhere closes it', () => {
    const s = screenAfter(display);
    assert.equal(codeClickAt(s, 1920, 1080, 1900 - 150, 1080 - 200), 'open');
    assert.equal(codeClickAt(s, 1920, 1080, 960, 540), null);
    assert.equal(codeClickAt(s, 600, 360, 600 - 75, 360 - 100), 'open', 'the box is smaller in a small window');
    assert.equal(codeClickAt(screenAfter(display, song, stageOf('Playing')), 1920, 1080, 1750, 880), null);
    assert.equal(codeClickAt(screenAfter({ ...display, songbook: null } as GameMessage), 1920, 1080, 1750, 880), null);
    assert.equal(codeClickAt(screenAfter({ ...display, codeFullScreen: true } as GameMessage), 1920, 1080, 1, 1), 'close');
  });
  test('the sync test covers all and flashes with the click', () => {
    const s = screenAfter(display, { type: 'syncTest', running: true, firstClickCoreSec: 100, latencyMs: 200 });
    const flashes = (sec: number) => frame(s, sec).painted.some(p => p.call === 'fill' && p.color === DEFAULT_THEME.text && p.rects[0]?.[2] === 2 * 1080 * 0.22);
    assert.deepEqual([100.1, 100.25, 100.4, 101.25].map(flashes), [false, true, false, true]);
  });
  test('the code: whole device pixels, and white around it as it came', () => {
    const qr = Array.from({ length: 33 }, (_, r) => Array.from({ length: 33 }, (_, c) => (r + c) % 2 === 0));
    const s = screenAfter({ ...display, songbook: { qr, url: '', pin: null } } as GameMessage);
    const modules = frame(s, 0, { scale: 1.5 }).in('#000000').find(p => p.rects.length > 100)!.rects;
    assert.equal(modules.length, 545);
    for (const value of modules.flat()) assert.ok(Math.abs(value * 1.5 - Math.round(value * 1.5)) < 1e-6);
    assert.equal(modules[0]![2]! * 1.5, 10);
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
  test('values in texts, also with C#\'s formats', () => {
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
  const painter = createPainter(ctx as unknown as CanvasRenderingContext2D, undefined, () => (made++, fakeCanvas()));
  const s = screenAfter(songOf([track(line(note(0, 4, 0, 'あ')), line(note(4, 4, 0, 'क')))]), stageOf('Playing'), tickAt(0, { beats: right(0, 2) }));
  warmUp(painter, s, around);
  assert.ok(ctx.text('あ').length && ctx.text('क').length);
  assert.equal(ctx.painted.at(-1)!.call, 'clearRect');
  const before = made;
  assert.ok(before > 10);
  for (let sec = 0; sec < 1; sec += 0.05) drawScreen(painter, s, around, sec);
  assert.equal(made, before);
  drawScreen(painter, s, { ...around, scale: 2 }, 0);
  assert.ok(made > before, 'another screen needs other glows');
});
