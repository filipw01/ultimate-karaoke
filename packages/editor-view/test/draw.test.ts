import assert from 'node:assert/strict';
import { describe, test } from 'node:test';
import {
  addFlag, cut, insertNote, markRange, moveNotes, pickDownbeat, setActiveSinger, setDoubts, setEnd, setLoop, setSong, setStart, toggleAlign, togglePick,
} from '@uk/editor-model';
import type { EditorState } from '@uk/editor-model';
import { DEFAULT_THEME as theme, WORKSHOP_SIZES, hitAt, menuTargetAt, notesBottom, arrange, arrangedFor, drawFrame, pointerDown, pointerMove } from '../src/index.ts';
import type { PitchTrack, Scene, Stage, Viewport } from '../src/index.ts';
import { FakeContext, at, open, paused, playing, sceneOf, select, stageOf, yOf } from './helpers.ts';

const song = open([': 10 4 60 a', '* 14 4 62 b_', '- 25', 'R 30 4 64 c_', 'G 40 4 64 d_', 'F 50 4 64 e_', ': 300 4 64 far_'], {
  audio_duration: 60,
});

function draw(stage: Stage, scene: Partial<Scene> = {}): FakeContext {
  const canvas = new FakeContext();
  drawFrame(canvas.context, sceneOf(stage, scene));
  return canvas;
}
const drawn = (editor: EditorState, scene: Partial<Scene> = {}, view: Partial<Viewport> = {}) => draw(stageOf(editor, view), scene);

/** The notes' fills: x, top, width, height. */
const bodies = (canvas: FakeContext, height = 13) => canvas.painted.filter(p => p.call === 'fill' && p.args[3] === height);
/** The x of upright lines in a colour. */
const uprights = (canvas: FakeContext, color: string) =>
  canvas.in(color).filter(p => p.call === 'stroke').flatMap(p => p.path.filter((_, i) => i % 2 === 0).map(([x]) => x));

describe('notes', () => {
  test('only those on the screen, each where it belongs', () => {
    const canvas = drawn(song);
    assert.deepEqual(bodies(canvas).map(p => p.args.slice(0, 4)),
      [[100, yOf(60)], [140, yOf(62)], [300, yOf(64)], [400, yOf(64)], [500, yOf(64)]].map(([x, y]) => [x, y! - 6.5, 40, 13]));
    assert.deepEqual(bodies(drawn(song, {}, { scrollX: 2500 })).map(p => p.args[0]), [500]);
  });

  test('each type in its colours, with its sign above', () => {
    const canvas = drawn(song);
    assert.deepEqual(bodies(canvas).map(p => p.args[4]), [3, 3, 1, 1, 3]);
    const { golden, rap, goldenRap, freestyle } = theme.notes;
    assert.deepEqual(bodies(canvas).map(p => p.color), [theme.singers[1], golden.fill, rap.fill, goldenRap.fill, freestyle.fill]);
    const borders = canvas.painted.filter(p => p.call === 'stroke' && p.args.length === 5).map(p => p.color);
    assert.deepEqual(borders, [theme.singers[1], golden.border, rap.border, goldenRap.border, freestyle.border]);
    assert.deepEqual(canvas.texts().filter(text => /^[★RGF]$/.test(text)), ['★', 'R', 'G', 'F']);
  });

  test('the syllable, with a dot for a space at its end; none when it wouldn\'t fit', () => {
    assert.deepEqual(drawn(song).texts().filter(text => /^[a-e]·?$/.test(text)), ['a', 'b·', 'c·', 'd·', 'e·']);
    assert.ok(!drawn(song, {}, { zoom: 2 }).texts().includes('a'));
    const dots = drawn(song).in(theme.joined).filter(p => p.path.length === 1).map(p => p.path[0]![0]);
    assert.deepEqual(dots, [136], 'the red dot of the one without a space');
  });

  test('selected, cut, hollow', () => {
    const alphas = (editor: EditorState, scene = {}) => bodies(drawn(editor, scene)).slice(0, 2).map(p => p.alpha);
    const { fill } = theme;
    assert.deepEqual(alphas(select(song, 0)), [fill.selected, fill.normal]);
    assert.equal(drawn(select(song, 0)).in(theme.selection).length, 1);
    assert.deepEqual(alphas({ ...cut(select(song, 0)), selection: { kind: 'none' } }), [fill.cut, fill.normal]);
    assert.deepEqual(alphas(select(song, 0), { hollow: true }), [fill.hollowSelected, fill.hollow]);
  });

  test('a problem has a red border and a sign; what was found is marked', () => {
    const wrong = insertNote(song, { beat: 7, pitch: 60 });
    const canvas = drawn(wrong);
    assert.equal(canvas.in(theme.problem).length, 2);
    assert.ok(canvas.texts().includes('⚠ a'));
    const found = drawn(song, { found: { ids: new Set([0, 1]), current: 1 } });
    assert.deepEqual([found.in(theme.found).length, found.in(theme.foundCurrent).length], [1, 1]);
  });

  test('a strip over a line the engine wasn\'t sure about, as far as it is on the screen', () => {
    const unsure = { kind: 'unsure', line: 1, startMs: 1000 + 10 * 50 } as const;
    const draft = setDoubts(setSong(song, { draft: true }), [unsure, { kind: 'lyrics', artist: 'Other', title: 'Song' }]);
    const strips = (canvas: FakeContext) => canvas.in(theme.doubt).filter(p => p.call === 'fillRect' && p.alpha === 1).map(p => [p.args[0], p.args[2]]);
    assert.deepEqual(strips(drawn(draft)), [[100, 80]]);
    assert.deepEqual(strips(drawn(draft, {}, { scrollX: 140 })), [[0, 40]]);
    assert.deepEqual(strips(drawn(setSong(draft, { draft: false }))), []);
    assert.equal(arrangedFor(arrange(song), draft), false);
  });

  test('line breaks; a selected one tells its beat', () => {
    assert.deepEqual(uprights(drawn(song), theme.lineBreak), [250]);
    const canvas = drawn(select(song, 2));
    assert.deepEqual(uprights(canvas, theme.lineBreakSelected), [250]);
    assert.ok(canvas.texts().includes('break @25'));
  });

  test('with the whole song on the screen, line breaks are thin lines and leave the notes to be seen', () => {
    const paint = (editor: EditorState) => drawn(editor, {}, { zoom: 0.5 }).in(theme.lineBreak);
    assert.deepEqual(paint(song).map(p => [p.call, p.width, p.dash.length, p.alpha < 0.5]), [['stroke', 1, 0, true]], 'no diamond');
    const dots = (zoom: number) => drawn(song, {}, { zoom }).in(theme.joined).filter(p => p.path.length === 1).length;
    assert.ok(dots(10) > 0);
    assert.equal(dots(0.5), 0);
  });
});

describe('a duet', () => {
  const duet = open(['P1', ': 10 4 60 a_', ': 20 4 62 both_', '- 30', 'P2', ': 12 4 64 b_', ': 20 4 62 both_', '- 40']);
  const { singers } = theme;

  test('the other singer\'s notes lie below, paler and with a dashed border', () => {
    const canvas = drawn(duet);
    assert.deepEqual(bodies(canvas).map(p => [p.args[0], p.color]), [[120, singers[2]], [100, singers[1]], [200, singers[1]]]);
    const borders = canvas.painted.filter(p => p.call === 'stroke' && p.args.length === 5);
    assert.deepEqual(borders.map(p => [p.color, p.alpha, p.dash.length]),
      [[singers[2], theme.otherSinger, 2], [singers[1], 1, 0], [singers[1], 1, 0], [singers[2], 1, 0]]);
    const second = bodies(drawn(setActiveSinger(duet, 2))).map(p => [p.args[0], p.color]);
    assert.deepEqual(second, [[100, singers[1]], [120, singers[2]], [200, singers[2]]], 'in song order for each');
  });

  test('a singer\'s own line break has their colour', () => {
    const canvas = drawn(duet);
    assert.ok(uprights(canvas, singers[1]).includes(300));
    assert.ok(uprights(canvas, singers[2]).includes(400));
  });
});

describe('the grid', () => {
  const { grid } = theme;
  const lines = (editor: EditorState, scene = {}, view = {}) => {
    const canvas = drawn(editor, scene, { width: 400, ...view });
    return (['measure', 'beat', 'half', 'single', 'measureClicked', 'beatClicked'] as const).map(level => uprights(canvas, grid[level]));
  };

  test('measures, beats, halves and single beats, each line once', () => {
    const [measure, beat, half, single] = lines(song);
    assert.deepEqual([measure, beat, half], [[0, 320], [80, 160, 240, 400], [40, 120, 200, 280, 360]]);
    assert.equal(single!.length, 41 - 11);
  });

  test('far out no single beats; brighter with the metronome', () => {
    assert.deepEqual(lines(song, {}, { zoom: 3.9 })[3], []);
    const [measure, beat, , , measureClicked, beatClicked] = lines(song, { metronome: true });
    assert.deepEqual([measure, beat, measureClicked, beatClicked], [[], [], [0, 320], [80, 160, 240, 400]]);
  });

  test('counted from the downbeat, also one between two beats', () => {
    assert.deepEqual(lines(pickDownbeat(song, 4.5))[0], [45, 365]);
    assert.deepEqual(lines(open([], { headers: ['#DOWNBEATOFFSET:1025'] }))[0], [5, 325]);
  });

  test('rows between the pitches, with the C\'s names', () => {
    const canvas = drawn(song);
    assert.deepEqual(canvas.in(theme.rows.octave).filter(p => p.path[0]?.[0] === 0 && p.path[1]?.[0] === 1000).map(p => p.path[0]![1])
      .filter(y => y !== 74 && y !== 474), [yOf(59.5), yOf(71.5)]);
    assert.deepEqual(canvas.texts().filter(text => /^C\d$/.test(text)), ['C4', 'C5']);
  });

  test('the ruler', () => {
    assert.deepEqual(drawn(song, {}, { width: 350, zoom: 5 }).texts().filter(text => text.includes(':')), ['0:01', '0:02', '0:03', '0:04']);
    const start = drawn(song, {}, { scrollX: -110, width: 111, zoom: 5 }).texts();
    assert.deepEqual(start.filter(text => text.includes(':')), ['0:00', '0:01'], 'nothing before the song');
    assert.deepEqual(drawn(song, {}, { width: 199 }).texts().filter(text => text.includes(':')), ['0:01.0', '0:01.5'], 'closer up more of them');
  });
});

describe('markers', () => {
  test('GAP, START, END, flags', () => {
    const canvas = drawn(addFlag(setEnd(setStart(song, 1.25), 4000), 70));
    assert.deepEqual([theme.gap, theme.start, theme.end].map(color => uprights(canvas, color)), [[0], [50], [600]]);
    assert.deepEqual(['START', 'END', 'flag @70'].map(text => canvas.texts().includes(text)), [true, true, true]);
    assert.deepEqual(uprights(canvas, theme.flagSelected), [700]);
  });

  test('START after the first note is red', () => {
    const canvas = drawn(moveNotes(select(setStart(song, 1.4), 0), { beats: -5 }));
    assert.deepEqual([uprights(canvas, theme.start), uprights(canvas, theme.startWrong)], [[], [80]]);
  });

  test('far out only as many lines as can be told apart', () => {
    const [measure, beat, half] = [theme.grid.measure, theme.grid.beat, theme.grid.half].map(color => uprights(drawn(song, {}, { zoom: 0.3 }), color).filter(x => x > 0));
    assert.deepEqual([beat, half], [[], []]);
    assert.ok(measure!.length > 10 && measure!.every((x, i) => !i || x - measure![i - 1]! >= 16));
  });

  test('the range: a bar on the ruler with a bracket at each end; the loop in its own colour', () => {
    const canvas = drawn(setLoop(song, 60, 80));
    const color = theme.loop.line;
    assert.deepEqual(uprights(canvas, color), [600, 800]);
    assert.deepEqual(canvas.in(color).filter(p => p.call === 'fillRect').map(p => p.args),
      [[600, 74, 200, 400], [600, 493, 200, 3], [600, 482, 3, 14], [600, 482, 8, 3], [797, 482, 3, 14], [792, 482, 8, 3]]);
    const marked = drawn(markRange(song, 'in', 60));
    assert.equal(marked.in(color).length, 0);
    assert.deepEqual(marked.in(theme.loop.off).map(p => p.args).slice(1), [[600, 493, 400, 3], [600, 482, 3, 14], [600, 482, 8, 3]], 'an open end has no bracket');
    assert.equal(drawn(setLoop(song, 200, 220)).in(color).length, 0);
  });

  test('the playhead with its handle; while it is dragged its time in a bubble that stays on the screen', () => {
    const { line, text } = theme.playhead;
    for (const canvas of [drawn(song), drawn(song, playing)]) {
      assert.deepEqual([uprights(canvas, line), canvas.in(line).map(p => p.call)], [[960], ['stroke', 'fill']]);
      assert.equal(canvas.in(text).filter(p => `${p.args[0]}`.includes(':')).length, 0);
    }
    assert.equal(drawn(song, { playheadMs: 9000 }).in(line).length, 0);
    const held = pointerDown(stageOf(song), paused, at(960, 200)).stage;
    const bubble = draw(held);
    assert.ok(bubble.in(text).some(p => p.args[0] === '0:05.800'));
    const box = bubble.in(line).find(p => p.call === 'fill')!.args as number[];
    assert.ok(box[0]! + box[2]! <= 1000 && box[0]! > 900, box.join());
  });

  test('a faint line under the mouse, but not while something is dragged or picked', () => {
    const { hover } = theme.playhead;
    const over = (stage: Stage) => uprights(draw(stage), hover);
    const stage = { ...stageOf(song), pointer: { x: 333, y: 200 } };
    assert.deepEqual([over(stage), over(stageOf(song))], [[333.5], []]);
    assert.deepEqual(over({ ...stage, editor: togglePick(song, 'gap') }), []);
    assert.deepEqual(over(pointerDown(stageOf(song), paused, at(960, 200)).stage), []);
  });

  test('the downbeat markers, while they can be dragged, where they are dragged to', () => {
    const markers = (stage: Stage) => {
      const canvas = draw(stage);
      return [theme.downbeat.marker, theme.downbeat.active].map(color => canvas.in(color).map(p => p.path[0]![0]));
    };
    const aligning = stageOf(toggleAlign(song), { width: 400 });
    assert.deepEqual(markers(stageOf(song)), [[], []]);
    assert.deepEqual(markers(aligning), [[0, 320], []]);
    const held = pointerMove(pointerDown(aligning, paused, at(320, 5)).stage, at(325, 5)).stage;
    assert.deepEqual(markers(held), [[], [5, 325]]);
    assert.deepEqual(uprights(draw(held), theme.grid.measure), [5, 325]);
  });

  test('what a click would pick', () => {
    const labels = (editor: EditorState, x: number) =>
      draw({ ...stageOf(editor), pointer: { x, y: 300 } }).texts().filter(text => /^(GAP|START|END|DOWN)/.test(text));
    assert.deepEqual(labels(togglePick(song, 'gap'), 44), ['GAP 1200ms']);
    assert.deepEqual(labels(togglePick(song, 'start'), 44), ['START 1.22s']);
    assert.deepEqual(labels(togglePick(song, 'end'), 44), ['END 1220ms']);
    assert.deepEqual(labels(togglePick(song, 'downbeat'), 44), ['DOWNBEAT']);
    assert.deepEqual(draw(stageOf(togglePick(song, 'gap'))).texts().includes('GAP 1200ms'), false);
  });

  test('the notes to paste, and the rubber band', () => {
    const pasting = draw({ ...stageOf(cut(select(song, 0, 1))), pointer: { x: 604, y: 300 } });
    assert.deepEqual(pasting.in(theme.paste).filter(p => p.call === 'fillRect').map(p => p.args[0]), [600, 640]);
    const held = pointerMove(pointerDown(stageOf(song), paused, at(600, 200, { mod: true })).stage, at(640, 250)).stage;
    assert.deepEqual(draw(held).in(theme.box.line).filter(p => p.call === 'strokeRect').map(p => p.args.map(n => Math.round(+n))), [[600, 200, 40, 50]]);
  });
});

describe('sound', () => {
  test('the waveform: the loudest peak of each pixel, in between when zoomed in', () => {
    const values = new Float32Array(3000);
    values[750 + 75] = 1; // 100 ms after beat 0: x = 20
    const heights = (zoom: number, edited = false) => {
      const color = theme.waveform[edited ? 'edited' : 'vocals'];
      const path = drawn(song, { peaks: { values, perSecond: 750 }, edited }, { zoom }).in(color).find(p => p.alpha === theme.waveform.opacity)!.path;
      return path.filter((_, i) => i % 2 === 0).map(([x, y]) => [x, Math.round(74 / 2 - y)]);
    };
    assert.deepEqual(heights(10), [[20, 37]]);
    assert.deepEqual(heights(10, true), [[20, 37]]);
    const close = heights(100);
    assert.ok(close.length > 2 && close.every(([x]) => x! > 190 && x! < 210));
  });

  test('cleanup ranges: muted, sung again, being recorded; nothing of it without the strip', () => {
    const cleaned = open([], { cleanup_segments: [
      { start_ms: 1500, end_ms: 2000 }, { start_ms: 3000, end_ms: 4000, patched: true }, { start_ms: 90000, end_ms: 91000 },
    ] });
    const canvas = drawn(cleaned);
    assert.deepEqual([theme.cleanup.muted, theme.cleanup.recorded].map(color => canvas.in(color).map(p => p.args)),
      [[[100, 0, 100, 74]], [[400, 0, 200, 74]]]);
    const { id } = cleaned.chart.cleanup[0]!;
    assert.equal(drawn(cleaned, { recording: { id, running: true } }).in(theme.cleanup.recording).length, 1);
    assert.equal(drawn(cleaned, { recording: { id, running: false } }).in(theme.cleanup.armed).length, 1);
    const hidden = drawn(cleaned, { peaks: { values: [1, 1, 1], perSecond: 1 } }, { waveform: 0 });
    assert.deepEqual([theme.cleanup.muted, theme.waveform.background, theme.waveform.vocals].map(color => hidden.in(color)
      .filter(p => p.alpha !== theme.fill.normal).filter(p => p.call !== 'strokeRect').length), [0, 0, 0]);
  });

  const track = (frames: [beat: number, pitch: number][]): PitchTrack =>
    ({ timesMs: frames.map(([beat]) => 1000 + beat * 50), pitches: frames.map(([, pitch]) => pitch), stepMs: 50 });
  const rects = (canvas: FakeContext, color: string) => canvas.in(color).filter(p => p.call === 'fillRect')
    .map(p => [p.args[0], (274 - (+p.args[1]! + +p.args[3]! / 2)) / 15 + 62, p.args[2]].map(n => Math.round(+n! * 100) / 100));

  test('the pitch line: what was sung, only on the screen', () => {
    const line = track([[-50, 60], [10, 60.4], [11, NaN], [12, 99], [300, 60]]);
    assert.deepEqual(rects(drawn(song, { pitchLine: line }), theme.pitchLine), [[100, 60.4, 2]]);
    assert.deepEqual(rects(drawn(song, { recordedPitchLine: line }), theme.recordedPitchLine), [[100, 60.4, 2]]);
  });

  test('the voice: hits on the note in any octave, misses where they were sung; what looks the same is one block', () => {
    const voice = track([[10, 72.3], [11, 47.9], [12, 60.9], [13, 63], [14, 62], [20, 61], [30, 64]]);
    const canvas = drawn(song, { voice });
    assert.deepEqual(rects(canvas, theme.voice.normal), [[100, 60, 30]]);
    assert.deepEqual(rects(canvas, theme.voice.golden), [[140, 62, 10]]);
    assert.deepEqual(rects(canvas, theme.voice.rap), [[300, 64, 10]]);
    assert.deepEqual(rects(canvas, theme.voice.miss), [[130, 63, 10], [200, 61, 10]]);
  });

  test('the microphone: its tolerance, nothing between the notes, not on the other singer\'s', () => {
    const mic = track([[10, 63], [20, 61]]);
    assert.deepEqual(rects(drawn(song, { mic }), theme.mic.miss), [[100, 63, 10]]);
    const canvas = drawn(song, { mic, tolerance: 3 });
    assert.deepEqual([rects(canvas, theme.mic.miss), rects(canvas, theme.mic.normal)], [[], [[100, 60, 10]]]);
    const duet = open(['P1', ': 10 4 60 a_', 'P2', ': 20 4 60 b_']);
    assert.deepEqual(rects(drawn(duet, { mic: track([[10, 60], [20, 60]]) }), theme.mic.normal), [[100, 60, 10]]);
    assert.equal(drawn(song, { micDots: mic }).in(theme.micDots)[0]?.path.length, 4);
  });
});

describe('a frame', () => {
  test('takes only what is on the screen from a long song', () => {
    const long = open(Array.from({ length: 2000 }, (_, i) => `: ${i * 6} 4 60 a_`), { audio_duration: 700 });
    const frames = Float64Array.from({ length: 28000 }, (_, i) => i * 25);
    const voice: PitchTrack = { timesMs: frames, pitches: frames.map(() => 60), stepMs: 25 };
    const canvas = drawn(long, { voice, pitchLine: voice, peaks: { values: new Float32Array(525000), perSecond: 750 } }, { scrollX: 50000 });
    assert.equal(bodies(canvas).filter(p => p.alpha === theme.fill.normal).length, 18); // beats 4998 to 5100
    assert.ok(canvas.painted.length < 450, `${canvas.painted.length}`);
  });

  test('leaves the canvas as it was: no opacity, no dashes', () => {
    const canvas = drawn(addFlag(setLoop(select(song, 0, 2), 60, 80), 70));
    assert.equal(canvas.globalAlpha, 1);
    canvas.strokeRect(1, 2, 3, 4);
    assert.deepEqual(canvas.painted.at(-1)?.dash, []);
  });

  test('the arranged notes last until the chart or the singer changes', () => {
    const arranged = arrange(song);
    assert.deepEqual([song, select(song, 0), setLoop(song, 0, 20)].map(s => arrangedFor(arranged, s)), [true, true, true]);
    assert.equal(arrangedFor(arranged, insertNote(song, { beat: 0, pitch: 60 })), false);
  });
});

test('Workshop ruler, lyrics and waveform use the same positions for drawing and editing', () => {
  const stage = stageOf(song, { height: 400, waveform: 60, sizes: WORKSHOP_SIZES });
  const canvas = draw(stage);
  assert.equal(hitAt(stage, paused, { x: 120, y: 25 }).on, 'ruler');
  assert.equal(menuTargetAt(stage, { x: 120, y: 370 }).on, 'waveform');
  assert.notEqual(menuTargetAt(stage, { x: 120, y: 50 }).on, 'waveform');
  assert.equal(notesBottom(stage.view), 316);
  assert.ok(canvas.painted.some(p => p.call === 'fillText' && p.args[0] === 'a' && p.args[2] === 332));
  assert.ok(canvas.in(theme.waveform.background).some(p => p.args[1] === 340));
});

test('where the blade cuts, and what something has snapped to', () => {
  const blade: Stage = { ...stageOf(song), blade: true };
  const line = (x: number, y: number, scene: Partial<Scene> = {}) =>
    draw({ ...blade, pointer: { x, y } }, scene).in(theme.blade).map(p => [p.path[0]![0], p.alpha, p.dash.length]);
  assert.deepEqual(line(123, yOf(60)), [[120, 1, 2]], 'at the beat');
  assert.deepEqual(line(77, 200), [[77, 0.4, 2]], 'nothing to cut');
  assert.deepEqual([line(123, yOf(60), { playing: true }), line(123, 20)], [[], []]);
  const held = pointerDown(stageOf(song), paused, at(120, yOf(60))).stage;
  const dragged = (x: number, alt = false) => uprights(draw(pointerMove(held, at(x, yOf(60), { alt })).stage), theme.snap);
  assert.deepEqual([dragged(230), dragged(230, true), dragged(210)], [[250], [], []]);
});
