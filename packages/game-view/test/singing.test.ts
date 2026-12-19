/** The singing screen of docs/ui/tv-singing.html: lanes that share a fixed area, marks, blind mode, the time line, the ground. */
import assert from 'node:assert/strict';
import { describe, test } from 'node:test';
import { createPainter, drawScreen, receive } from '../src/index.ts';
import type { GameMessage, LaneInfo, MicMark, Picture, SettingsMessage, SongMessage } from '../src/index.ts';
import { pointsText } from '../src/draw-lane.ts';
import { gameLayout } from '../src/layout.ts';
import { COVER_SHADE, groundTone } from '../src/ground.ts';
import { DEFAULT_THEME, withAlpha } from '../src/theme.ts';
import {
  FakeContext, around, contextOf, fakeCanvas, frame, isGradient, isPattern, laneOf, line, note, right, screenAfter, songOf, stageOf, tickAt, track,
} from './helpers.ts';
import type { Painted } from './helpers.ts';

const { blue: BLUE, red: RED } = DEFAULT_THEME.players;
const settings = (rest: Partial<SettingsMessage> = {}): SettingsMessage =>
  ({ type: 'settings', noteBarStyle: 'Black', hideGridLines: true, reduceEffects: true, ...rest });
const near = (got: number[] | undefined, expected: number[], what = '') =>
  assert.deepEqual(got?.map(v => Math.round(v)), expected.map(v => Math.round(v)), what);
/** One phrase of 20 beats (2 s from 0 s). */
const phrase = [track(line(note(0, 10, 0, 'one '), note(10, 10, 0, 'two')), line(note(100, 4, 0, 'next')))];
const lanesOf = (count: number, rest: Partial<LaneInfo> = {}) => Array.from({ length: count }, (_, i) => laneOf(i + 1, 0, 0, rest));
const singing = (song: SongMessage, ...more: GameMessage[]) => screenAfter(settings(), song, stageOf('Playing'), ...more);
/** Lane 0 has sung its first note right, at 1 s. */
const sungAt1 = (song: SongMessage) => singing(song, tickAt(0.1), tickAt(1, { beats: right(0, 10), running: false, scores: [4820] }));
const isCircle = (p: Painted) => p.rects.length === 1 && p.rects[0]![2] === p.rects[0]![3] && p.rects[0]![2]! < 40;
const TEXTS: Record<string, string> = { 'display.time_left': '{0} left', 'display.then_song': 'then {0}' };
const t = (key: string) => TEXTS[key] ?? `<${key}>`;
const picture = (width = 400, height = 400): Picture => ({ image: { name: 'picture' } as unknown as CanvasImageSource, width, height });

describe('one to four lanes share a fixed area', () => {
  const layouts = [1, 2, 3, 4].map(count => gameLayout(1920, 1080, count));
  test('from 4.5 % to 75 % of the height, in equal lanes with equal gaps', () => {
    for (const { boxes } of layouts) {
      near([boxes[0]!.y, boxes.at(-1)!.y + boxes.at(-1)!.height], [0.045 * 1080, 0.75 * 1080], `${boxes.length}`);
      assert.equal(new Set(boxes.map(b => Math.round(b.height))).size, 1);
      const gaps = boxes.slice(1).map((b, i) => b.y - boxes[i]!.y - boxes[i]!.height);
      assert.equal(new Set(gaps.map(Math.round)).size, Math.min(1, gaps.length));
      near(boxes.map(b => b.x + b.width / 2), boxes.map(() => 960));
    }
  });
  test('one singer has one tall lane, four have four', () => {
    const [one, , , four] = layouts;
    assert.ok(one!.boxes[0]!.height > 4 * four!.boxes[0]!.height);
    assert.ok(four!.boxes[0]!.height > 150);
  });
  test('the notes sit inside their lane, below the name', () => {
    for (const { boxes, lanes, labelSize } of layouts) {
      lanes.forEach((notes, i) => {
        const box = boxes[i]!;
        assert.ok(notes.y >= box.y + labelSize && notes.y + notes.height <= box.y + box.height);
        assert.ok(notes.x > box.x && notes.x + notes.width < box.x + box.width);
      });
    }
  });
  test('the rows stay as they were: 16 for one or two singers, 12 for more', () =>
    assert.deepEqual(layouts.map(l => l.rows), [16, 16, 12, 12]));
  test('lyrics of the drawing\'s size under the lanes: 3.4 % and 2 % of the width', () => {
    for (const { lineSize, nextSize, lyrics, boxes } of layouts) {
      near([lineSize, nextSize], [66, 38.4]);
      assert.ok(lyrics.y > boxes.at(-1)!.y + boxes.at(-1)!.height);
    }
  });
  test('a small window: smaller, and nothing negative', () => {
    const small = gameLayout(320, 180, 4);
    assert.ok(small.lineSize < 15);
    for (const rect of [...small.boxes, ...small.lanes, small.lyrics]) assert.ok(rect.width >= 0 && rect.height >= 0);
  });
  test('a narrow window takes its sizes from the width', () => assert.ok(gameLayout(800, 1080, 1).lineSize < 30));
});

describe('in each lane: the name, the microphone\'s badge and the points', () => {
  const four = songOf(phrase, [
    laneOf(1, 0, 0, { name: 'Ania' }), laneOf(2, 0, 0, { name: 'Michał' }),
    laneOf(3, 0, 0, { name: 'Ola', color: 'blue', mark: 'striped' }), laneOf(4, 0, 0, { name: '', micName: 'Red, taped', color: 'red', mark: 'striped' }),
  ]);
  const ctx = frame(singing(four, tickAt(1, { scores: [4820, 4310, 3960, 2150], running: false })), 1);
  test('names in the microphone\'s colour, without a name the microphone\'s', () => {
    assert.deepEqual(['ANIA', 'MICHAŁ', 'OLA', 'RED, TAPED'].map(name => ctx.text(name)[0]?.color), [BLUE, RED, BLUE, RED]);
  });
  test('the points at the right of the lane, in white, in groups of three', () => {
    const layout = gameLayout(1920, 1080, 4);
    const points = ['4\u202f820', '4\u202f310', '3\u202f960', '2\u202f150'].map(text => ctx.text(text)[0]!);
    assert.ok(points.every(p => p.color === DEFAULT_THEME.text && p.args[1] === layout.boxes[0]!.x + layout.boxes[0]!.width - 0.9 * layout.unit));
    assert.deepEqual(points.map(p => Math.round(p.args[2] as number) < Math.round(layout.lanes[points.indexOf(p)]!.y)), [true, true, true, true]);
    assert.deepEqual([pointsText(0), pointsText(999), pointsText(10_000)], ['0', '999', '10\u202f000']);
  });
  test('a badge before each name, and no meter and no label above the lane', () => {
    const badges = ctx.painted.filter(p => p.call === 'fill' && isCircle(p) && (p.color === BLUE || p.color === RED || isPattern(p.color)));
    assert.equal(badges.length, 4);
    assert.ok(!ctx.painted.some(p => p.call === 'fill' && p.rects.length === 5));
    assert.ok(!ctx.texts().some(t => /Player|\d{4}$/.test(t)));
  });
  test('the lanes are there before their first phrase, empty', () => {
    const late = frame(singing(songOf([track(line(note(100, 10)))], lanesOf(2)), tickAt(1, { running: false })), 1);
    assert.deepEqual(late.texts().filter(t => t.startsWith('PLAYER')), ['PLAYER 1', 'PLAYER 2']);
    const boxes = gameLayout(1920, 1080, 2).boxes;
    assert.equal(late.painted.filter(p => p.call === 'fill' && boxes.some(b => p.rects[0]?.[1] === b.y && p.rects[0]?.[3] === b.height)).length, 2);
  });
});

describe('a microphone\'s mark is on its badge and on what it sang', () => {
  const sungFills = (mark: MicMark, color: LaneInfo['color'] = 'blue') => {
    const ctx = frame(sungAt1(songOf(phrase, [laneOf(1, 0, 0, { mark, color })])), 1);
    const notes = gameLayout(1920, 1080, 1).lanes[0]!;
    return { ctx, fills: ctx.painted.filter(p => p.call === 'fillRect' && p.clip !== null && (p.args[1] as number) > notes.y) };
  };
  const tileOf = (p: Painted) => contextOf((p.color as unknown as { image: HTMLCanvasElement }).image);
  test('plain: the colour', () => assert.deepEqual(sungFills('plain').fills.map(p => p.color), [withAlpha(BLUE, 0.85)]));
  test('striped: white stripes across the colour', () => {
    const [fill] = sungFills('striped').fills;
    assert.ok(isPattern(fill!.color));
    const tile = tileOf(fill!);
    assert.ok(tile.in(BLUE).length && tile.painted.some(p => p.call === 'stroke' && p.color === DEFAULT_THEME.text));
  });
  test('dotted: white dots on the colour', () => {
    const [fill] = sungFills('dotted').fills;
    const tile = tileOf(fill!);
    assert.ok(tile.in(BLUE).length && tile.painted.some(p => p.call === 'fill' && p.color === DEFAULT_THEME.text && isCircle(p)));
  });
  test('ring: the colour, hollow inside', () => {
    const [outer, inner] = sungFills('ring').fills;
    assert.equal(outer!.color, withAlpha(BLUE, 0.85));
    assert.ok((inner!.args[3] as number) < (outer!.args[3] as number) && inner!.color !== outer!.color);
  });
  test('a sung pattern gets a dark patch behind its syllable only', () => {
    for (const mark of ['plain', 'striped', 'dotted', 'ring'] as const) {
      assert.equal(sungFills(mark).ctx.in('rgba(9, 8, 24, 0.88)').length, mark === 'plain' ? 0 : 1);
    }
  });
  test('the four marks differ without colour: by white, or by a hole', () => {
    const looks = (['plain', 'striped', 'dotted', 'ring'] as const).map(mark => {
      const { fills } = sungFills(mark);
      return isPattern(fills[0]!.color) ? tileOf(fills[0]!).painted.map(p => `${p.call} ${isCircle(p)}`).join() : `${fills.length}`;
    });
    assert.equal(new Set(looks).size, 4);
  });
  test('the badge carries the mark too', () => {
    const badge = (mark: MicMark) => {
      const { ctx } = sungFills(mark);
      return ctx.painted.find(p => (p.call === 'fill' || p.call === 'stroke') && isCircle(p) && (p.color === BLUE || isPattern(p.color)))!;
    };
    assert.equal(badge('plain').color, BLUE);
    assert.ok(isPattern(badge('striped').color) && isPattern(badge('dotted').color));
    assert.notEqual(badge('striped').color, badge('dotted').color);
    assert.deepEqual([badge('ring').call, badge('ring').color], ['stroke', BLUE]);
  });
  test('eight colours', () => {
    for (const color of ['violet', 'orange', 'white', 'pink'] as const) {
      assert.ok(sungFills('plain', color).fills.some(p => p.color === withAlpha(DEFAULT_THEME.players[color], 0.85)), color);
    }
  });
});

describe('blind mode', () => {
  const both = (rest: Partial<SongMessage>) => frame(sungAt1(songOf(phrase, [laneOf(1)], rest)), 1);
  test('hide the notes: no notes to sing, but what was sung, and the points', () => {
    const shown = both({});
    const hidden = both({ hideNotes: true });
    assert.ok(shown.in('#ffffff3a').length);
    assert.equal(hidden.in('#ffffff3a').length, 0, 'no bars');
    assert.ok(!hidden.texts().includes('one'), 'no syllables in the bars');
    assert.deepEqual(hidden.in(withAlpha(BLUE, 0.85)).map(p => p.args), shown.in(withAlpha(BLUE, 0.85)).map(p => p.args));
    assert.ok(hidden.text('4\u202f820').length);
    assert.ok(hidden.text('one two').length, 'the lyrics stay');
  });
  test('hide the points: none in the lanes, the rest as usual', () => {
    const hidden = both({ hidePoints: true });
    assert.equal(hidden.text('4\u202f820').length, 0);
    assert.ok(hidden.text('PLAYER 1').length && hidden.in(withAlpha(BLUE, 0.85)).length);
    assert.ok(!hidden.texts().some(t => /\d \d/.test(t)));
  });
});

describe('the time line', () => {
  const at = (sec: number, rest: Partial<SongMessage> = {}, speed = 1) =>
    frame(singing(songOf(phrase, [laneOf(1)], rest), tickAt(sec, { running: false, speed })), sec, { t });
  test('a thin line along the bottom edge over the full width, in white', () => {
    const ctx = at(25);
    near(ctx.in(withAlpha('#ffffff', 0.13))[0]!.args as number[], [0, 1080 - 8, 1920, 8]);
    near(ctx.in(withAlpha('#ffffff', 0.69))[0]!.args as number[], [0, 1080 - 8, 480, 8]);
  });
  test('small type above it: the time left at the right, no title, no artist, no pills', () => {
    const ctx = at(65);
    const left = ctx.text('0:35 left')[0]!;
    const { timeSide, unit } = gameLayout(1920, 1080, 1);
    near([timeSide], [0.864 * unit]);
    assert.equal(left.color, withAlpha('#ffffff', 0.55));
    assert.ok(!ctx.texts().some(text => text.includes('Nine Lives') || text.includes('The Test Cats')), 'on the plan and the result');
    assert.equal(left.args[1], 1920 - timeSide);
    assert.ok((left.args[2] as number) > 1080 - 60 && (left.args[2] as number) < 1080 - 8);
    assert.ok(!ctx.texts().includes('1:05'), 'no time sung');
    assert.ok(!ctx.painted.some(p => p.color === withAlpha('#ffffff', 0.15)), 'no pill');
  });
  test('then the next song', () => assert.ok(at(65, { nextTitle: 'Houdini' }).text('0:35 left · then Houdini').length));
  test('the speed, when it is not 1, small at the left', () => {
    const speed = at(1, {}, 0.75).text('0.75×')[0]!;
    assert.equal(speed.args[1], gameLayout(1920, 1080, 1).timeSide);
    assert.ok(!at(1).texts().includes('1×'));
  });
  test('no timeline: no line and no time', () => {
    const ctx = at(1, { timeline: null });
    assert.ok(!ctx.texts().some(t => t.includes(':')));
    assert.equal(ctx.in(withAlpha('#ffffff', 0.69)).length, 0);
  });
});

test('nothing else on the screen while a song runs', () => {
  const ctx = frame(sungAt1(songOf(phrase, lanesOf(2))), 1, { t });
  assert.deepEqual(ctx.texts().filter(text => text !== 'one' && text !== 'two').sort(),
    ['0', '4\u202f820', 'PLAYER 1', 'PLAYER 2', 'next', 'one two', 'one two', '1:39 left'].sort());
});

describe('the lyrics', () => {
  const duet = [track(line(note(0, 20, 0, 'first'))), track(line(note(0, 20, 0, 'second')))];
  test('a duet with four singers: two lines, each in its first singer\'s colour', () => {
    const ctx = frame(singing(songOf(duet, [laneOf(1), laneOf(2, 1), laneOf(3), laneOf(4, 1)]), tickAt(1, { running: false })), 1);
    const lyric = (text: string) => ctx.text(text).filter(p => p.font.startsWith('700'));
    assert.deepEqual([lyric('first')[1]!.color, lyric('second')[1]!.color], [BLUE, RED]);
    const size = (text: string) => Number(/([\d.]+)px/.exec(lyric(text)[0]!.font)![1]);
    assert.ok(size('first') < 66 && size('first') > 40);
    const layout = gameLayout(1920, 1080, 4);
    assert.ok((lyric('first')[0]!.args[2] as number) > layout.boxes[3]!.y + layout.boxes[3]!.height);
  });
  test('a white microphone\'s sweep shows: the line not yet sung is dimmer', () => {
    const ctx = frame(singing(songOf(phrase, [laneOf(1, 0, 0, { color: 'white' })]), tickAt(1, { running: false })), 1);
    const [base, swept] = ctx.text('one two');
    assert.notEqual(base!.color, swept!.color);
  });
});

describe('the ground without a video', () => {
  const draw = (pictures: Partial<typeof around.pictures>, sec = 1, lanes = lanesOf(2), hasVideo = false) =>
    frame(screenAfter(songOf(phrase, lanes), stageOf('Playing', { hasVideo }), tickAt(sec, { running: false })), sec,
      { pictures: { ...around.pictures, ...pictures } });
  const ground = (ctx: FakeContext) => ctx.images().find(p => (p.args[3] as number) > 1920)!;
  test('the cover\'s colours: blurred, larger than the screen, never the cover itself', () => {
    const cover = picture();
    const ctx = draw({ cover, background: picture(1920, 1080) });
    const image = ground(ctx);
    assert.ok(image && image.args[0] !== cover.image && image.alpha === 1);
    assert.ok(!ctx.images().some(p => p.args[0] === cover.image));
    const [, x, y, width, height] = image.args as number[];
    assert.ok(x! < 0 && y! < 0 && x! + width! > 1920 && y! + height! > 1080);
  });
  test('it drifts slowly with the clock', () => {
    const cover = picture();
    const place = (sec: number) => (ground(draw({ cover }, sec)).args as number[]).slice(1, 3);
    const [a, b, c] = [place(1), place(1.05), place(9)];
    assert.ok(Math.hypot(b[0]! - a[0]!, b[1]! - a[1]!) < 2, 'slowly');
    assert.ok(Math.hypot(c[0]! - a[0]!, c[1]! - a[1]!) > 10, 'but it moves');
  });
  test('made once per picture, from the cover, else the background', () => {
    const made: HTMLCanvasElement[] = [];
    const ctx = new FakeContext();
    const painter = createPainter(ctx as unknown as CanvasRenderingContext2D, undefined, () => {
      const canvas = fakeCanvas();
      made.push(canvas);
      return canvas;
    });
    const background = picture(1920, 1080);
    const s = screenAfter(songOf(phrase), stageOf('Playing', { hasVideo: false }), tickAt(1, { running: false }));
    const pictures = { ...around.pictures, background };
    drawScreen(painter, s, { ...around, pictures }, 1);
    const count = made.length;
    assert.ok(contextOf(made[0]!).images()[0]!.args[0] === background.image);
    drawScreen(painter, s, { ...around, pictures }, 2);
    assert.equal(made.length, count);
  });
  test('no picture at all: the night of the start screen, with its purple and teal glows', () => {
    const made: HTMLCanvasElement[] = [];
    const ctx = new FakeContext();
    const painter = createPainter(ctx as unknown as CanvasRenderingContext2D, undefined, () => {
      const canvas = fakeCanvas();
      made.push(canvas);
      return canvas;
    });
    const s = screenAfter(songOf(phrase, [laneOf(1), laneOf(2, 0, 0, { color: 'pink' })]), stageOf('Playing'), tickAt(1, { running: false }));
    receive(s, stageOf('Playing', { hasVideo: false }));
    drawScreen(painter, s, around, 1);
    const painted = made.flatMap(c => contextOf(c).painted);
    const stops = painted.filter(p => isGradient(p.color)).flatMap(p => (p.color as unknown as { stops: [number, string][] }).stops.map(([, c]) => c));
    assert.deepEqual([...new Set(stops)].sort(), ['#0b5a7e', '#0b5a7e00', '#4a1f8a', '#4a1f8a00']);
    assert.ok(painted.some(p => p.color === 'rgb(13, 11, 26)'), 'on the night');
    assert.ok(ctx.images().some(p => (p.args[3] as number) > 1920));
    assert.ok(!ctx.painted.some(p => p.color === 'rgba(13, 11, 26, 0.7)'), 'the night needs no shade');
  });
  test('a cover is shaded with the night as the between-songs page shades its picture', () => {
    const ctx = draw({ cover: picture() });
    const after = ctx.painted.slice(ctx.painted.findIndex(p => p.call === 'drawImage' && (p.args[3] as number) > 1920));
    assert.ok(after.some(p => p.call === 'fillRect' && p.color === 'rgba(13, 11, 26, 0.7)'));
  });
  test('the colours chosen: a white or a grey cover comes out dark enough for white words and pale pills', () => {
    const luminance = (rgb: readonly number[]) => {
      const [r, g, b] = rgb.map(c => (c / 255 <= 0.04045 ? c / 255 / 12.92 : ((c / 255 + 0.055) / 1.055) ** 2.4));
      return 0.2126 * r! + 0.7152 * g! + 0.0722 * b!;
    };
    const againstWhite = (rgb: readonly number[]) => 1.05 / (luminance(rgb) + 0.05);
    assert.deepEqual(groundTone(null), [13, 11, 26], 'no cover: the night');
    const white = groundTone([255, 255, 255]);
    const grey = groundTone([128, 128, 128]);
    assert.deepEqual(white, [86, 84, 95]);
    assert.deepEqual(grey, [48, 46, 57]);
    for (const tone of [white, grey, groundTone(null)]) assert.ok(againstWhite(tone) >= 7, `white words on ${tone}: ${againstWhite(tone).toFixed(1)}`);
    assert.ok(luminance(grey) < luminance(white) && luminance(groundTone(null)) < luminance(grey));
    assert.equal(COVER_SHADE, 0.7);
  });
  test('no square cover and no title', () => {
    const ctx = draw({ cover: picture() });
    assert.ok(!ctx.texts().includes('Nine Lives'));
    assert.equal(ctx.images().filter(p => (p.args[3] as number) > 300).length, 1);
  });
  test('a video that arrives late fades in for half a second', () => {
    const cover = picture();
    const s = screenAfter(songOf(phrase), stageOf('Playing', { hasVideo: false }), tickAt(1, { running: false }));
    const ctx = new FakeContext();
    const painter = createPainter(ctx as unknown as CanvasRenderingContext2D, undefined, fakeCanvas);
    const alphaAt = (sec: number) => {
      ctx.painted = [];
      drawScreen(painter, s, { ...around, pictures: { ...around.pictures, cover } }, sec);
      return ctx.images().find(p => (p.args[3] as number) > 1920)?.alpha ?? 0;
    };
    assert.equal(alphaAt(10), 1);
    receive(s, stageOf('Playing', { hasVideo: true }));
    assert.equal(alphaAt(10.1), 1);
    assert.ok(Math.abs(alphaAt(10.35) - 0.5) < 0.01);
    assert.equal(alphaAt(10.7), 0);
    assert.equal(ctx.painted[0]!.call, 'clearRect');
    receive(s, stageOf('Playing', { hasVideo: false }));
    assert.equal(alphaAt(11), 1, 'gone again: the ground at once');
  });
});

test('today\'s messages, without the new fields, draw as with their defaults', () => {
  const lanes = [laneOf(1), laneOf(2)].map(({ micName: _, mark: __, ...old }) => old as LaneInfo);
  const { hideNotes: _, hidePoints: __, ...old } = songOf(phrase, lanes);
  const draw = (song: SongMessage) => JSON.stringify(frame(sungAt1(song), 1).painted.map(p => [p.call, p.args, `${p.color}`]));
  assert.deepEqual(draw(old as SongMessage), draw(songOf(phrase, lanesOf(2))));
});
